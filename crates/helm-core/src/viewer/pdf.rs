//! One page per PDF preview job, with a private, killable renderer process.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use base64::prelude::{Engine, BASE64_STANDARD};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use helm_api::{PdfPageSnapshot, PdfPreviewFallback as Fallback, PdfPreviewSnapshot as Snapshot};
use helm_platform::pdf_process::{self, PdfProcessError};
use helm_vfs::{VPath, VfsProvider};

const INPUT_LIMIT: usize = 12 * 1024 * 1024;
const AXIS_LIMIT: u16 = 1536;
const PIXEL_LIMIT: u32 = 1_048_576;
const PNG_LIMIT: usize = 4 * 1024 * 1024 + 32 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(5);
static ACTIVE_JOBS: AtomicUsize = AtomicUsize::new(0);

/// Cancellation token for a page job.
#[derive(Clone, Default)]
pub struct PdfCancellation(Arc<AtomicBool>);

impl PdfCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Render one page of a bounded PDF submitted through the VFS.
pub trait PdfPreviewPort: Send + Sync {
    fn render(
        &self,
        bytes: Vec<u8>,
        page: u32,
        deadline: Instant,
        cancellation: &PdfCancellation,
    ) -> Snapshot;
}

/// Production adapter for the resource-limited worker in the application binary.
pub struct ProcessPdfPreviewPort;

impl PdfPreviewPort for ProcessPdfPreviewPort {
    fn render(
        &self,
        bytes: Vec<u8>,
        page: u32,
        deadline: Instant,
        cancellation: &PdfCancellation,
    ) -> Snapshot {
        if bytes.len() > INPUT_LIMIT {
            return fallback(page, Fallback::InputLimit);
        }
        let mut request = Vec::with_capacity(8 + bytes.len());
        request.extend(page.to_le_bytes());
        request.extend((bytes.len() as u32).to_le_bytes());
        request.extend(bytes);
        let reply = match pdf_process::run(&request, deadline, || cancellation.is_cancelled()) {
            Ok(reply) => reply,
            Err(error) => {
                return fallback(
                    page,
                    match error {
                        PdfProcessError::IsolationUnavailable => Fallback::IsolationUnavailable,
                        PdfProcessError::TimedOut => Fallback::TimedOut,
                        PdfProcessError::Cancelled | PdfProcessError::RendererFailed => {
                            Fallback::RendererFailed
                        }
                    },
                )
            }
        };
        match serde_json::from_slice(&reply) {
            Ok(Snapshot::Ready { snapshot }) if valid_page(&snapshot, page) => {
                Snapshot::Ready { snapshot }
            }
            Ok(rejected @ Snapshot::Fallback { page: returned, .. }) if page == returned => {
                rejected
            }
            _ => fallback(page, Fallback::RendererFailed),
        }
    }
}

fn valid_page(page: &PdfPageSnapshot, requested: u32) -> bool {
    page.page == requested
        && (1..=page.page_count).contains(&requested)
        && fits(page.width, page.height)
        && page.png_base64.len() <= 4 * PNG_LIMIT.div_ceil(3)
        && page.png_base64.starts_with("iVBORw0KGgo")
}

fn fits(width: u16, height: u16) -> bool {
    (1..=AXIS_LIMIT).contains(&width)
        && (1..=AXIS_LIMIT).contains(&height)
        && u32::from(width) * u32::from(height) <= PIXEL_LIMIT
}

fn fallback(page: u32, reason: Fallback) -> Snapshot {
    Snapshot::Fallback {
        page,
        reason,
        page_count: None,
    }
}

/// Called before application startup. The private worker handles exactly one
/// request and exits. Its only document input and output are the inherited pipes.
pub fn run_pdf_worker_if_requested() -> Option<i32> {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(pdf_process::WORKER_ARG))
    {
        return None;
    }
    let mut input = std::io::stdin().lock();
    let mut page = [0; 4];
    let mut length = [0; 4];
    if input
        .read_exact(&mut page)
        .and_then(|()| input.read_exact(&mut length))
        .is_err()
    {
        return Some(1);
    }
    if pdf_process::prepare_worker().is_err() {
        return Some(pdf_process::ISOLATION_EXIT);
    }
    let page = u32::from_le_bytes(page);
    let length = u32::from_le_bytes(length) as usize;
    if length > INPUT_LIMIT {
        return Some(1);
    }
    let mut data = vec![0; length];
    if input.read_exact(&mut data).is_err() {
        return Some(1);
    }
    let result = render_page(data, page);
    let mut output = std::io::stdout().lock();
    let wrote = serde_json::to_writer(&mut output, &result).is_ok() && output.flush().is_ok();
    Some(i32::from(!wrote))
}

fn render_page(data: Vec<u8>, number: u32) -> Snapshot {
    if !data[..data.len().min(1024)]
        .windows(5)
        .any(|part| part == b"%PDF-")
    {
        return fallback(number, Fallback::Unsupported);
    }
    // Hayro accepts the empty password for some encrypted files. Helm keeps
    // encrypted documents on the metadata path even in that case.
    if has_encrypt_name(&data) {
        return fallback(number, Fallback::Encrypted);
    }
    let pdf = match Pdf::new(data) {
        Ok(pdf) if !pdf.pages().is_empty() => pdf,
        Err(LoadPdfError::Decryption(_)) => return fallback(number, Fallback::Encrypted),
        _ => return fallback(number, Fallback::Corrupt),
    };
    let Ok(page_count) = u32::try_from(pdf.pages().len()) else {
        return fallback(number, Fallback::RenderLimit);
    };
    let Some(page) = number
        .checked_sub(1)
        .and_then(|index| pdf.pages().iter().nth(index as usize))
    else {
        return Snapshot::Fallback {
            page: number,
            reason: Fallback::PageOutOfRange,
            page_count: Some(page_count),
        };
    };
    let (width, height) = page.render_dimensions();
    let Some((scale, pixel_width, pixel_height)) = bounded_scale(width, height) else {
        return fallback(number, Fallback::RenderLimit);
    };
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            ..PixmapSettings::default()
        },
    );
    let Ok(png) = pixmap.into_png() else {
        return fallback(number, Fallback::RendererFailed);
    };
    if png.len() > PNG_LIMIT {
        return fallback(number, Fallback::RenderLimit);
    }
    Snapshot::Ready {
        snapshot: PdfPageSnapshot {
            page: number,
            page_count,
            width: pixel_width,
            height: pixel_height,
            png_base64: BASE64_STANDARD.encode(png),
        },
    }
}

fn bounded_scale(width: f32, height: f32) -> Option<(f32, u16, u16)> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut scale = 2.0f64
        .min(f64::from(AXIS_LIMIT) / f64::from(width.max(height)))
        .min((f64::from(PIXEL_LIMIT) / (f64::from(width) * f64::from(height))).sqrt())
        as f32;
    for _ in 0..2 {
        let pixels = ((width * scale) as u16, (height * scale) as u16);
        if fits(pixels.0, pixels.1) {
            return Some((scale, pixels.0, pixels.1));
        }
        scale = scale.next_down();
    }
    None
}

fn has_encrypt_name(data: &[u8]) -> bool {
    data.iter()
        .enumerate()
        .filter(|&(_, &byte)| byte == b'/')
        .any(|(position, _)| {
            let mut suffix = &data[position + 1..];
            for expected in b"Encrypt" {
                match suffix {
                    [b'#', high, low, rest @ ..]
                        if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() =>
                    {
                        let digit = |byte: u8| {
                            if byte.is_ascii_digit() {
                                byte - b'0'
                            } else {
                                byte.to_ascii_lowercase() - b'a' + 10
                            }
                        };
                        if (digit(*high) << 4 | digit(*low)) != *expected {
                            return false;
                        }
                        suffix = rest;
                    }
                    [byte, rest @ ..] if byte == expected => suffix = rest,
                    _ => return false,
                }
            }
            suffix.first().is_none_or(|byte| {
                *byte == 0 || byte.is_ascii_whitespace() || b"()<>[]{}/%".contains(byte)
            })
        })
}

pub(super) struct PdfJob {
    page: u32,
    deadline: Instant,
    cancellation: PdfCancellation,
    result: Option<mpsc::Receiver<Snapshot>>,
    last: Snapshot,
}

pub(super) struct PdfSource {
    pub provider: Arc<dyn VfsProvider + Send + Sync>,
    pub path: VPath,
    pub file_size: u64,
    pub chunk_size: usize,
}

struct Permit;

impl Permit {
    fn acquire() -> Option<Self> {
        ACTIVE_JOBS
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (active < 2).then_some(active + 1)
            })
            .ok()?;
        Some(Self)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        ACTIVE_JOBS.fetch_sub(1, Ordering::AcqRel);
    }
}

impl PdfJob {
    pub(super) fn start(source: PdfSource, port: Arc<dyn PdfPreviewPort>, page: u32) -> Self {
        let deadline = Instant::now() + TIME_LIMIT;
        let mut job = Self {
            page,
            deadline,
            cancellation: PdfCancellation::default(),
            result: None,
            last: Snapshot::Loading { page },
        };
        if page == 0 {
            job.last = fallback(page, Fallback::PageOutOfRange);
        } else if source.file_size > INPUT_LIMIT as u64 {
            job.last = fallback(page, Fallback::InputLimit);
        } else if let Some(permit) = Permit::acquire() {
            let cancellation = job.cancellation.clone();
            let (send, receive) = mpsc::channel();
            let worker = std::thread::Builder::new()
                .name("helm-pdf-preview".into())
                .spawn(move || {
                    let _permit = permit;
                    let result = match read_pdf(source, deadline, &cancellation) {
                        Ok(bytes) => port.render(bytes, page, deadline, &cancellation),
                        Err(reason) => fallback(page, reason),
                    };
                    if !cancellation.is_cancelled() {
                        let _ = send.send(result);
                    }
                });
            if worker.is_ok() {
                job.result = Some(receive);
            } else {
                job.last = fallback(page, Fallback::IsolationUnavailable);
            }
        } else {
            job.last = fallback(page, Fallback::Busy);
        }
        job
    }

    pub(super) fn page(&self) -> u32 {
        self.page
    }

    pub(super) fn snapshot(&mut self) -> Snapshot {
        if let Some(receiver) = &self.result {
            self.last = match receiver.try_recv() {
                Ok(snapshot) => snapshot,
                Err(mpsc::TryRecvError::Disconnected) => {
                    fallback(self.page, Fallback::RendererFailed)
                }
                Err(mpsc::TryRecvError::Empty) if Instant::now() >= self.deadline => {
                    self.cancellation.cancel();
                    fallback(self.page, Fallback::TimedOut)
                }
                Err(mpsc::TryRecvError::Empty) => return Snapshot::Loading { page: self.page },
            };
            self.result = None;
        }
        self.last.clone()
    }
}

impl Drop for PdfJob {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

fn read_pdf(
    source: PdfSource,
    deadline: Instant,
    cancellation: &PdfCancellation,
) -> Result<Vec<u8>, Fallback> {
    let verify = || {
        if Instant::now() >= deadline || cancellation.is_cancelled() {
            Err(Fallback::TimedOut)
        } else {
            Ok(())
        }
    };
    verify()?;
    let mut reader = source
        .provider
        .read(&source.path)
        .map_err(|_| Fallback::ReadFailed)?;
    let mut content = Vec::with_capacity(source.file_size as usize);
    let mut buf = vec![0; source.chunk_size.min(64 * 1024)];
    loop {
        verify()?;
        let need = buf.len().min(INPUT_LIMIT + 1 - content.len());
        let count = reader
            .read(&mut buf[..need])
            .map_err(|_| Fallback::ReadFailed)?;
        verify()?;
        if count == 0 {
            return Ok(content);
        }
        if content.len() + count > INPUT_LIMIT {
            return Err(Fallback::InputLimit);
        }
        content.extend_from_slice(&buf[..count]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::{ViewerMode, ViewerOpenOptions, ViewerSession};
    use helm_api::PdfPageAction;
    use helm_testkit::FakeVfs;
    use std::io::{Cursor, Write};

    const PDF: &[u8] = include_bytes!("../../tests/fixtures/pdf/pages.pdf");

    #[test]
    fn viewer_pdf_reads_a_zip_member_and_renders_its_requested_page() {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file("pages.pdf", zip::write::SimpleFileOptions::default())
            .expect("archive member");
        archive.write_all(PDF).expect("write fixture");
        let parent = Arc::new(
            FakeVfs::builder()
                .dir("/")
                .file_with_content(
                    "/files.zip",
                    archive.finish().expect("valid zip").into_inner(),
                )
                .build(),
        );
        let archive = Arc::new(helm_vfs::ZipArchiveProvider::new(
            parent,
            VPath::parse("/files.zip").expect("archive path"),
        ));
        let data = read_pdf(
            PdfSource {
                provider: archive,
                path: VPath::parse("/pages.pdf").expect("archive member"),
                file_size: PDF.len() as u64,
                chunk_size: 31,
            },
            Instant::now() + TIME_LIMIT,
            &PdfCancellation::default(),
        )
        .expect("read archive member");
        assert_eq!(data, PDF);
        let Snapshot::Ready { snapshot } = render_page(data, 2) else {
            panic!("second page rendered")
        };
        assert_eq!(
            (
                snapshot.page,
                snapshot.page_count,
                snapshot.width,
                snapshot.height
            ),
            (2, 2, 200, 160)
        );
    }

    #[test]
    fn viewer_pdf_caps_input_and_render_sizes() {
        let provider = Arc::new(
            FakeVfs::builder()
                .dir("/")
                .file("/large.pdf", INPUT_LIMIT as u64 + 1)
                .build(),
        );
        let mut viewer = ViewerSession::open(
            provider,
            VPath::parse("/large.pdf").expect("path"),
            ViewerOpenOptions {
                mode: ViewerMode::Hex,
                ..ViewerOpenOptions::default()
            },
        )
        .expect("open");
        assert_eq!(
            viewer.query_pdf_preview(),
            fallback(1, Fallback::InputLimit)
        );
        let (scale, width, height) = bounded_scale(900_000.0, 900_000.0).expect("bounded raster");
        assert!(scale < 2.0 && fits(width, height));
        assert!(bounded_scale(f32::INFINITY, 100.0).is_none());
        assert!(bounded_scale(100.0, 0.0).is_none());
    }

    #[test]
    fn viewer_pdf_falls_back_for_hostile_documents() {
        let encrypted = include_bytes!("../../tests/fixtures/pdf/encrypted.pdf");
        assert_eq!(
            render_page(encrypted.to_vec(), 1),
            fallback(1, Fallback::Encrypted)
        );
        assert_eq!(
            render_page(b"%PDF-1.7\nbroken".to_vec(), 1),
            fallback(1, Fallback::Corrupt)
        );
    }

    struct GatedRender {
        started: mpsc::Sender<u32>,
        cancelled: mpsc::Sender<u32>,
    }

    impl PdfPreviewPort for GatedRender {
        fn render(
            &self,
            data: Vec<u8>,
            page: u32,
            deadline: Instant,
            cancellation: &PdfCancellation,
        ) -> Snapshot {
            self.started.send(page).expect("report requested page");
            if page == 1 {
                while !cancellation.is_cancelled() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(1));
                }
                if cancellation.is_cancelled() {
                    self.cancelled.send(page).expect("report cancellation");
                }
            }
            // Even a success that comes back late must belong only to its old job.
            render_page(data, page)
        }
    }

    #[test]
    fn viewer_pdf_navigation_cancels_old_work_and_never_publishes_its_page() {
        let provider = Arc::new(
            FakeVfs::builder()
                .dir("/")
                .file_with_content("/pages.pdf", PDF)
                .build(),
        );
        let mut viewer = ViewerSession::open(
            provider,
            VPath::parse("/pages.pdf").expect("path"),
            ViewerOpenOptions {
                mode: ViewerMode::Hex,
                ..ViewerOpenOptions::default()
            },
        )
        .expect("open");
        let (started, starts) = mpsc::channel();
        let (cancelled, cancellations) = mpsc::channel();
        viewer.set_pdf_preview_port(Arc::new(GatedRender { started, cancelled }));
        assert_eq!(viewer.query_pdf_preview(), Snapshot::Loading { page: 1 });
        assert_eq!(starts.recv_timeout(TIME_LIMIT).expect("first page work"), 1);
        viewer.navigate_pdf(PdfPageAction::Next);
        assert_eq!(
            cancellations
                .recv_timeout(TIME_LIMIT)
                .expect("obsolete page cancelled"),
            1
        );
        assert_eq!(
            starts.recv_timeout(TIME_LIMIT).expect("second page work"),
            2
        );
        let end = Instant::now() + TIME_LIMIT;
        loop {
            match viewer.query_pdf_preview() {
                Snapshot::Loading { page: 2 } => {
                    assert!(Instant::now() < end);
                    std::thread::yield_now();
                }
                Snapshot::Ready { snapshot } if snapshot.page == 2 => break,
                other => panic!("expected current page, got {other:?}"),
            }
        }
    }
}

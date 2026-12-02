//! Windows owns the consent dialog and elevates only the requested shell operation.
use super::{TrashError, TrashMoveOutcome, WINDOWS_TRASH_UNDO_UNAVAILABLE};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use windows::core::{implement, ComObject, Error, Ref, Result, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{E_ABORT, E_FAIL, E_INVALIDARG, S_OK};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, COPYENGINE_E_USER_CANCELLED,
    COPYENGINE_S_DONT_PROCESS_CHILDREN, COPYENGINE_S_USER_IGNORED, FILEOPERATION_FLAGS,
    FOFX_RECYCLEONDELETE, FOFX_SHOWELEVATIONPROMPT, FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS,
    FOF_NO_UI, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};

const FLAGS: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(
    FOF_NO_UI.0
        | FOF_NO_CONNECTED_ELEMENTS.0
        | FOF_ALLOWUNDO.0
        | FOFX_RECYCLEONDELETE.0
        | FOFX_SHOWELEVATIONPROMPT.0,
);

type Outcome = std::result::Result<TrashMoveOutcome, TrashError>;

pub(super) fn recycle(paths: &[PathBuf]) -> Vec<Outcome> {
    // Shell operations require an STA, even if the caller already belongs to an MTA.
    let result = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("helm-recycle".into())
            .spawn_scoped(scope, || recycle_in_apartment(paths))
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|_| "Windows Recycle Bin worker stopped".to_string())?
            .map_err(|e| e.to_string())
    });
    result.unwrap_or_else(|reason| {
        paths
            .iter()
            .map(|p| Err(refused(p, reason.clone())))
            .collect()
    })
}

fn refused(path: &Path, reason: String) -> TrashError {
    TrashError::Refused {
        path: crate::native_names::display_path_text(&path.to_string_lossy()).into_owned(),
        reason,
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances successful initialization on this worker thread.
        unsafe { CoUninitialize() };
    }
}

fn recycle_in_apartment(paths: &[PathBuf]) -> Result<Vec<Outcome>> {
    // SAFETY: COM pointers stay on this thread and drop before the apartment.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let _apartment = Apartment;
    let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL)? };
    unsafe { operation.SetOperationFlags(FLAGS)? };
    let items: Vec<_> = paths.iter().map(|p| queue(&operation, p)).collect();
    let mut batch_error = None;
    if items.iter().any(Result::is_ok) {
        batch_error = unsafe { operation.PerformOperations() }.err();
    }
    Ok(paths
        .iter()
        .zip(items)
        .map(|(path, item)| {
            let sink = item.map_err(|e| refused(path, e.to_string()))?;
            let status = HRESULT(sink.get().0.load(Ordering::Relaxed));
            // Windows also reports a completed recycle as a move of the whole subtree.
            if status == S_OK || status == COPYENGINE_S_DONT_PROCESS_CHILDREN {
                Ok(TrashMoveOutcome::MovedWithoutReceipt {
                    reason: WINDOWS_TRASH_UNDO_UNAVAILABLE.into(),
                })
            } else {
                // An unprocessed item never gets a PostDeleteItem callback. Retrying
                // it could repeat a UAC prompt the user already declined.
                let code = if status == E_ABORT {
                    batch_error.as_ref().map(Error::code).unwrap_or(status)
                } else {
                    status
                };
                Err(refused(path, refusal_reason(code)))
            }
        })
        .collect())
}

fn refusal_reason(code: HRESULT) -> String {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    if code == COPYENGINE_E_USER_CANCELLED || code == ERROR_CANCELLED.to_hresult() {
        "Recycle Bin operation cancelled".into()
    } else if code == COPYENGINE_S_USER_IGNORED || code == E_ABORT {
        "Windows skipped or refused the Recycle Bin operation".into()
    } else {
        Error::from_hresult(code).to_string()
    }
}

fn queue(operation: &IFileOperation, path: &Path) -> Result<ComObject<RecycleSink>> {
    if path.file_name().is_none() {
        return Err(Error::new(
            E_INVALIDARG,
            "Select a file or folder below the drive root",
        ));
    }
    let full = std::path::absolute(path).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let name = shell_name(&full);
    if name.contains(&0) {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&name, None)? };
    let sink = ComObject::new(RecycleSink(AtomicI32::new(E_ABORT.0)));
    unsafe { operation.DeleteItem(&item, sink.as_interface::<IFileOperationProgressSink>())? };
    Ok(sink)
}

// The shell parser wants DOS names. Keep the original spelling if stripping
// the prefix would change the target (for example a literal trailing dot).
fn shell_name(path: &Path) -> HSTRING {
    if let Some(share) = path.to_str().and_then(|s| s.strip_prefix(r"\\?\UNC\")) {
        // dunce validates components of drive paths; apply the same check to
        // server, share and descendants before converting a verbatim UNC path.
        let check = PathBuf::from(format!(r"\\?\C:\{share}"));
        if dunce::simplified(&check) != check {
            return HSTRING::from(format!(r"\\{share}"));
        }
    }
    HSTRING::from(dunce::simplified(path).as_os_str())
}

#[implement(IFileOperationProgressSink)]
struct RecycleSink(AtomicI32);

// Only the two delete callbacks carry state. Each queued item has its own sink.
impl IFileOperationProgressSink_Impl for RecycleSink_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<'_, IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(Error::new(E_ABORT, "This item cannot be recycled"));
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        status: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        self.0.store(status.0, Ordering::Relaxed);
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declining_the_windows_consent_prompt_reports_cancellation() {
        assert_eq!(
            refusal_reason(COPYENGINE_E_USER_CANCELLED),
            "Recycle Bin operation cancelled"
        );
    }

    #[test]
    fn shell_names_preserve_targets_with_no_equivalent_dos_spelling() {
        for (input, expected) in [
            (r"\\?\C:\a\b", r"C:\a\b"),
            (r"\\?\UNC\server\share\a", r"\\server\share\a"),
            (r"\\?\C:\a\b.", r"\\?\C:\a\b."),
            (r"\\?\UNC\server\share\b.", r"\\?\UNC\server\share\b."),
        ] {
            assert_eq!(shell_name(Path::new(input)), expected);
        }
    }

    #[test]
    fn a_recycle_request_allows_consent_and_vetoes_permanent_removal() {
        assert_ne!(FLAGS.0 & FOFX_SHOWELEVATIONPROMPT.0, 0);
        let sink = ComObject::new(RecycleSink(AtomicI32::new(E_ABORT.0)));
        let interface = sink.as_interface::<IFileOperationProgressSink>();
        // The pre-delete callback inspects only the proposed transfer flags.
        unsafe {
            assert!(interface.PreDeleteItem(0, None).is_err());
            assert!(interface
                .PreDeleteItem(TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32, None)
                .is_ok());
        }
    }
}

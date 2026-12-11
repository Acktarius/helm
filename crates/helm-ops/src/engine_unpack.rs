use helm_vfs::{ArchiveWalk, MountedProvider, WalkMember};

use super::*;
use crate::unpack;

/// Unpack consumes one ordered member stream. Other items use the width
/// negotiated between the providers serving their source and target.
pub(super) fn item_width(
    provider: &dyn VfsProvider,
    item: &PlanItem,
    request: &JobRequest,
) -> usize {
    if matches!(request, JobRequest::Unpack { .. }) {
        return 1;
    }
    let target = item.target();
    provider.parallel_items_between(item.source().unwrap_or(target), target)
}

pub(super) fn stream_failure(ctx: &ItemContext<'_>, error: VfsError) -> Executed {
    if ctx.control.interrupted() {
        Executed::Interrupted
    } else {
        Executed::Failed(error)
    }
}

#[derive(Default)]
pub(super) struct ItemStreams {
    pub split: Option<crate::split_combine::SplitReadStream>,
    unpack: Option<UnpackStream>,
}

struct UnpackStream {
    archive: helm_vfs::VPath,
    walk: ArchiveWalk,
    next_index: usize,
}

impl ItemStreams {
    pub(super) fn provider(
        &mut self,
        (shared, id, index): (&Arc<Shared>, u64, usize),
        request: Option<&JobRequest>,
        item: &PlanItem,
        ctx: &ItemContext<'_>,
    ) -> helm_vfs::Result<Option<MountedProvider>> {
        let Some(JobRequest::Unpack {
            sources,
            destination,
            each_to_separate_subdir,
            ..
        }) = request
        else {
            return Ok(None);
        };
        let Some(archive) = unpack::item_archive(
            shared.provider.as_ref(),
            item,
            sources,
            destination,
            *each_to_separate_subdir,
        )?
        else {
            return Ok(None);
        };
        let stream = self.select_stream(shared, id, archive, index, ctx.control.clone())?;
        let drained = |bytes| report_drained(shared, id, bytes);
        for earlier in replay_prefix(shared, id, stream, index) {
            stream.find(&earlier, drained)?;
        }
        let member = item.source().ok_or_else(|| missing_member(item.target()))?;
        let current = stream.find(member, drained)?;
        stream.next_index = index + 1;
        Ok(Some(unpack::mount_member(
            &shared.provider,
            member.clone(),
            current,
        )))
    }

    fn select_stream(
        &mut self,
        shared: &Shared,
        id: u64,
        archive: &helm_vfs::VPath,
        index: usize,
        control: Control,
    ) -> helm_vfs::Result<&mut UnpackStream> {
        if self
            .unpack
            .as_ref()
            .is_some_and(|stream| stream.archive != *archive || stream.next_index > index)
        {
            self.unpack = None;
        }
        match &mut self.unpack {
            Some(stream) => Ok(stream),
            empty => Ok(empty.insert(UnpackStream {
                archive: archive.clone(),
                walk: unpack::open_walk(
                    &shared.provider,
                    archive,
                    control,
                    super::archive_password::access(shared, id, archive),
                )?,
                next_index: 0,
            })),
        }
    }
}

impl UnpackStream {
    fn find(
        &mut self,
        source: &helm_vfs::VPath,
        mut drained: impl FnMut(u64),
    ) -> helm_vfs::Result<WalkMember> {
        let segments = source
            .segments()
            .strip_prefix(self.archive.segments())
            .ok_or_else(|| missing_member(source))?;
        while let Some(member) = self.walk.next_member(&mut drained)? {
            if member.info.segments == segments {
                return Ok(member);
            }
        }
        Err(missing_member(source))
    }
}

// Use planned order even when resuming halfway through. A later member can
// have the same normalized name as an earlier, already-completed member.
fn replay_prefix(
    shared: &Shared,
    id: u64,
    stream: &UnpackStream,
    index: usize,
) -> Vec<helm_vfs::VPath> {
    let jobs = lock(&shared.jobs);
    let Some(record) = jobs.get(&id) else {
        return Vec::new();
    };
    let mut prefix: Vec<_> = record.items[stream.next_index..index]
        .iter()
        .rev()
        .filter_map(PlanItem::source)
        .take_while(|source| source.segments().starts_with(stream.archive.segments()))
        .cloned()
        .collect();
    prefix.reverse();
    prefix
}

fn missing_member(path: &helm_vfs::VPath) -> VfsError {
    VfsError::NotFound {
        path: path.display(),
    }
}

fn report_drained(shared: &Arc<Shared>, id: u64, bytes: u64) {
    let event = {
        let mut jobs = lock(&shared.jobs);
        if let Some(record) = jobs.get_mut(&id) {
            // These bytes were decoded but are outside the planned output.
            record.progress.bytes_total = record.progress.bytes_total.saturating_add(bytes);
            record.progress.bytes_done = record.progress.bytes_done.saturating_add(bytes);
            record.measured_bytes = record.measured_bytes.saturating_add(bytes);
            push_timing_sample(
                &mut record.samples,
                shared.clock.now(),
                record.measured_bytes,
                record.measured_files,
            );
        }
        shared.touch(&mut jobs, id)
    };
    if let Some(event) = event {
        (shared.sink)(event);
    }
}

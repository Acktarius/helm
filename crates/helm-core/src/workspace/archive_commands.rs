use helm_api::{ArchiveTestArgs, ConflictPolicy, UnpackArgs};
use helm_ops::JobRequest;
use helm_vfs::{VPath, VfsName};

use super::{commands::parse_command_vpath, Workspace};
use crate::command::{CommandId, NameArgs, Registry};
use crate::error::Result;

const UNPACK: &str = "file.unpack";

pub(super) fn attach_handlers(registry: &mut Registry<Workspace>) -> Result<()> {
    registry.attach_handler(CommandId::new("file.pack"), pack)?;
    // A key binding supplies null. Explicit calls can supply an options object.
    registry.attach_handler(CommandId::new(UNPACK), |ws, args: Option<UnpackArgs>| {
        unpack(ws, args.unwrap_or_default())
    })?;
    registry.attach_handler(
        CommandId::new("file.archive_test"),
        |ws, ArchiveTestArgs| ws.test_archives().map(|_| ()),
    )
}

impl Workspace {
    pub(crate) fn test_archives(&mut self) -> Result<helm_api::JobId> {
        let sources = archive_sources(self)?;
        self.submit_job_returning_id(JobRequest::TestArchive { sources }, ConflictPolicy::Ask)
    }
}

fn archive_sources(ws: &mut Workspace) -> Result<Vec<VPath>> {
    let sources = ws.chosen_paths()?;
    if ws.active_tab_in_find_mode() {
        ws.ensure_archive_chains_mounted(&sources)?;
    }
    Ok(sources)
}

fn pack(ws: &mut Workspace, args: NameArgs) -> Result<()> {
    let sources = archive_sources(ws)?;
    let mut destination = ws.other_pane_path()?;
    destination.push(VfsName::from(args.name.as_str()));
    ws.submit_job(JobRequest::Pack {
        sources,
        destination,
    })
}

fn unpack(ws: &mut Workspace, args: UnpackArgs) -> Result<()> {
    let sources = archive_sources(ws)?;
    let destination = match args.dest {
        Some(dest) => parse_command_vpath(UNPACK, &dest)?,
        None => ws.other_pane_path()?,
    };
    ws.submit_job_with_policy(
        JobRequest::Unpack {
            sources,
            destination,
            each_to_separate_subdir: args.each_to_separate_subdir,
            preserve_paths: args.preserve_paths,
            filter: args.filter,
        },
        args.conflict_policy.unwrap_or(ConflictPolicy::Ask),
    )
}

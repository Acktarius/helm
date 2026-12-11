use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use helm_platform::fs_no_follow::open_regular_file;
use helm_vfs::{VPath, VfsError, WriteHandle, WriteOptions};

use crate::runner::{Executed, ItemContext, ItemMutation, PROGRESS_STEP};
use crate::{ConflictPolicy, OpsError, PlanItem};

pub(crate) fn plan(
    source: &Path,
    target: &VPath,
    policy: ConflictPolicy,
) -> crate::Result<PlanItem> {
    if policy != ConflictPolicy::Overwrite || !source.is_absolute() {
        return Err(OpsError::InvalidRequest {
            message: "publishing an edit requires an absolute local path and Overwrite".into(),
        });
    }
    let bytes = open_regular_file(source)
        .and_then(|file| file.metadata().map_err(Into::into))
        .map_err(|error| OpsError::InvalidRequest {
            message: format!("cannot open the local edit for publishing: {error}"),
        })?
        .len();
    Ok(PlanItem::publish_local_file(
        target.clone(),
        Some(source.to_owned()),
        bytes,
    ))
}

pub(crate) fn execute(item: &PlanItem, ctx: &ItemContext<'_>) -> Executed {
    match publish(item, ctx) {
        Ok(Some(bytes)) => Executed::Done {
            bytes,
            mutations: vec![ItemMutation::Irreversible {
                reason: "external edit replaced the source without an undo copy".into(),
            }],
        },
        Ok(None) => Executed::Interrupted,
        Err(error) => Executed::Failed(error),
    }
}

fn publish(item: &PlanItem, ctx: &ItemContext<'_>) -> Result<Option<u64>, VfsError> {
    let target = item.target();
    if ctx.control.interrupted() {
        return Ok(None);
    }
    let caps = ctx.provider.capabilities_at(target)?;
    if !caps.write || !caps.atomic_publish {
        return Err(VfsError::Unsupported {
            op: "publish_local_file",
        });
    }
    let source = open_source(item)?;
    let writer = ctx.provider.write(
        target,
        WriteOptions {
            no_replace: false,
            staging_tag: ctx.staging_tag.clone(),
            require_proof: false,
        },
    )?;
    stream(source, writer, ctx)
}

fn stream(
    mut source: File,
    mut writer: WriteHandle,
    ctx: &ItemContext<'_>,
) -> Result<Option<u64>, VfsError> {
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0;
    let mut announced = 0;
    while !ctx.control.interrupted() {
        let read = match source.read(&mut buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result.map_err(io_error)?,
        };
        if read == 0 {
            if ctx.control.interrupted() {
                return Ok(None);
            }
            writer.finish()?;
            return Ok(Some(bytes));
        }
        writer.write_all(&buffer[..read])?;
        bytes += read as u64;
        if bytes - announced >= PROGRESS_STEP {
            announced = bytes;
            if let Some(progress) = ctx.progress {
                progress(bytes);
            }
        }
    }
    Ok(None)
}

fn open_source(item: &PlanItem) -> Result<File, VfsError> {
    let path = item.local_file().ok_or(VfsError::Unsupported {
        op: "resume_edit_session_publish",
    })?;
    open_regular_file(path).map_err(io_error)
}

fn io_error(error: impl std::fmt::Display) -> VfsError {
    VfsError::Io {
        message: error.to_string(),
    }
}

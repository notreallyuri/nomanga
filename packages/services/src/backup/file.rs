use super::{Backup, VERSION};
use crate::error::{ServiceError, ServiceResult};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::io::{Read, Write};
use std::path::Path;

pub(crate) const MAX_BACKUP_DECOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;

pub fn write_file(path: &Path, backup: &Backup) -> ServiceResult<()> {
    let json = serde_json::to_vec(backup)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;

    crate::atomic::write(path, &compressed)?;

    Ok(())
}

pub fn read_file(path: &Path) -> ServiceResult<Backup> {
    let file = std::fs::File::open(path)?;

    let mut json = Vec::new();
    GzDecoder::new(file)
        .take(MAX_BACKUP_DECOMPRESSED_BYTES + 1)
        .read_to_end(&mut json)?;

    if json.len() as u64 > MAX_BACKUP_DECOMPRESSED_BYTES {
        return Err(ServiceError::BackupTooLarge {
            limit_bytes: MAX_BACKUP_DECOMPRESSED_BYTES,
        });
    }

    let backup: Backup = serde_json::from_slice(&json)?;

    if backup.version > VERSION {
        return Err(ServiceError::BackupVersion {
            found: backup.version,
            supported: VERSION,
        });
    }

    Ok(backup)
}

use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by the SQLite storage layer.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Storage mutex poisoned")]
    MutexPoisoned,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Logical category of a downloaded file, inferred automatically from its extension or source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadCategory {
    Video,
    Reel,
    Document,
    Archive,
    Audio,
    Software,
    Other,
}

impl DownloadCategory {
    /// Returns the stable database string identifier for the category.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Reel => "reel",
            Self::Document => "document",
            Self::Archive => "archive",
            Self::Audio => "audio",
            Self::Software => "software",
            Self::Other => "other",
        }
    }

    /// Parses a stored category string, falling back to `Other` for unknown values.
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "video" => Self::Video,
            "reel" => Self::Reel,
            "document" => Self::Document,
            "archive" => Self::Archive,
            "audio" => Self::Audio,
            "software" => Self::Software,
            _ => Self::Other,
        }
    }

    /// Infers a category from a filename extension.
    pub fn from_filename(filename: &str) -> Self {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());

        match ext.as_deref() {
            Some("mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "ts" | "m4v") => Self::Video,
            Some("pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "md") => {
                Self::Document
            }
            Some("zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso") => Self::Archive,
            Some("mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "opus") => Self::Audio,
            Some("exe" | "msi" | "msix" | "dmg" | "deb" | "rpm" | "apk" | "appimage") => {
                Self::Software
            }
            _ => Self::Other,
        }
    }

    /// Returns the IDM-style subfolder name inside the user's Downloads directory.
    pub fn subfolder_name(&self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Reel => "Reels",
            Self::Document => "Documents",
            Self::Archive => "Compressed",
            Self::Audio => "Music",
            Self::Software => "Programs",
            Self::Other => "General",
        }
    }
}

/// Lifecycle state of a download item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl DownloadStatus {
    /// Returns the stable database string identifier for the status.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// Parses a stored status string, falling back to `Failed` if unrecognized.
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "queued" => Self::Queued,
            "downloading" => Self::Downloading,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "cancelled" => Self::Cancelled,
            _ => Self::Failed,
        }
    }
}

/// Persistent progress state of a single HTTP byte-range segment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentState {
    pub id: u32,
    pub start_byte: u64,
    pub end_byte: u64,
    pub downloaded_bytes: u64,
    pub completed: bool,
}

impl SegmentState {
    /// Total inclusive length of this byte range.
    pub fn len(&self) -> u64 {
        if self.end_byte >= self.start_byte {
            self.end_byte - self.start_byte + 1
        } else {
            0
        }
    }
}

/// Persistent metadata record for a download job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub save_path: String,
    pub category: DownloadCategory,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub status: DownloadStatus,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub supports_range: bool,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Thread-safe SQLite repository for download records and segment states.
pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    /// Opens or creates a SQLite database file at `path` and initializes the schema.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.init_schema()?;
        Ok(storage)
    }

    /// Creates an in-memory SQLite database, primarily for tests.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.init_schema()?;
        Ok(storage)
    }

    fn init_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                filename TEXT NOT NULL,
                save_path TEXT NOT NULL,
                category TEXT NOT NULL,
                total_bytes INTEGER,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                etag TEXT,
                last_modified TEXT,
                supports_range INTEGER NOT NULL DEFAULT 0,
                error_message TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS segments (
                download_id TEXT NOT NULL,
                segment_id INTEGER NOT NULL,
                start_byte INTEGER NOT NULL,
                end_byte INTEGER NOT NULL,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                completed INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (download_id, segment_id),
                FOREIGN KEY (download_id) REFERENCES downloads(id) ON DELETE CASCADE
            );
            "#,
        )?;
        Ok(())
    }

    /// Inserts or updates a download record.
    pub fn upsert_download(&self, record: &DownloadRecord) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        conn.execute(
            r#"
            INSERT INTO downloads (
                id, url, filename, save_path, category, total_bytes, downloaded_bytes,
                status, etag, last_modified, supports_range, error_message, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(id) DO UPDATE SET
                url = excluded.url,
                filename = excluded.filename,
                save_path = excluded.save_path,
                category = excluded.category,
                total_bytes = excluded.total_bytes,
                downloaded_bytes = excluded.downloaded_bytes,
                status = excluded.status,
                etag = excluded.etag,
                last_modified = excluded.last_modified,
                supports_range = excluded.supports_range,
                error_message = excluded.error_message,
                updated_at = excluded.updated_at
            "#,
            params![
                record.id,
                record.url,
                record.filename,
                record.save_path,
                record.category.as_str(),
                record.total_bytes.map(|v| v as i64),
                record.downloaded_bytes as i64,
                record.status.as_str(),
                record.etag,
                record.last_modified,
                if record.supports_range { 1i64 } else { 0i64 },
                record.error_message,
                record.created_at.to_rfc3339(),
                record.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Fetches a single download record by its ID.
    pub fn get_download(&self, id: &str) -> Result<Option<DownloadRecord>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        let mut stmt = conn.prepare(
            r#"
            SELECT id, url, filename, save_path, category, total_bytes, downloaded_bytes,
                   status, etag, last_modified, supports_range, error_message, created_at, updated_at
            FROM downloads
            WHERE id = ?1
            "#,
        )?;
        stmt.query_row(params![id], Self::row_to_download)
            .optional()
            .map_err(StorageError::from)
    }

    /// Lists all download records ordered by most recently created first.
    pub fn list_downloads(&self) -> Result<Vec<DownloadRecord>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        let mut stmt = conn.prepare(
            r#"
            SELECT id, url, filename, save_path, category, total_bytes, downloaded_bytes,
                   status, etag, last_modified, supports_range, error_message, created_at, updated_at
            FROM downloads
            ORDER BY created_at DESC
            "#,
        )?;
        let rows = stmt.query_map([], Self::row_to_download)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Updates status, downloaded byte count, and optional error message for an existing download.
    pub fn update_status(
        &self,
        id: &str,
        status: DownloadStatus,
        downloaded_bytes: u64,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        conn.execute(
            r#"
            UPDATE downloads
            SET status = ?2,
                downloaded_bytes = ?3,
                error_message = ?4,
                updated_at = ?5
            WHERE id = ?1
            "#,
            params![
                id,
                status.as_str(),
                downloaded_bytes as i64,
                error_message,
                Utc::now().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Deletes a download record and cascades to its segments.
    pub fn delete_download(&self, id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        conn.execute("DELETE FROM downloads WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Atomically replaces all saved segment states for `download_id`.
    pub fn save_segments(&self, download_id: &str, segments: &[SegmentState]) -> Result<(), StorageError> {
        let mut conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id = ?1", params![download_id])?;
        {
            let mut stmt = tx.prepare(
                r#"
                INSERT INTO segments (download_id, segment_id, start_byte, end_byte, downloaded_bytes, completed)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
            )?;
            for seg in segments {
                stmt.execute(params![
                    download_id,
                    seg.id as i64,
                    seg.start_byte as i64,
                    seg.end_byte as i64,
                    seg.downloaded_bytes as i64,
                    if seg.completed { 1i64 } else { 0i64 },
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Retrieves all segment states for `download_id` ordered by `segment_id`.
    pub fn get_segments(&self, download_id: &str) -> Result<Vec<SegmentState>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::MutexPoisoned)?;
        let mut stmt = conn.prepare(
            r#"
            SELECT segment_id, start_byte, end_byte, downloaded_bytes, completed
            FROM segments
            WHERE download_id = ?1
            ORDER BY segment_id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![download_id], |row| {
            Ok(SegmentState {
                id: row.get::<_, i64>(0)? as u32,
                start_byte: row.get::<_, i64>(1)? as u64,
                end_byte: row.get::<_, i64>(2)? as u64,
                downloaded_bytes: row.get::<_, i64>(3)? as u64,
                completed: row.get::<_, i64>(4)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    fn row_to_download(row: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadRecord> {
        let category_str: String = row.get(4)?;
        let total_bytes: Option<i64> = row.get(5)?;
        let downloaded_bytes: i64 = row.get(6)?;
        let status_str: String = row.get(7)?;
        let supports_range: i64 = row.get(10)?;
        let created_str: String = row.get(12)?;
        let updated_str: String = row.get(13)?;

        let created_at = DateTime::parse_from_rfc3339(&created_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        let updated_at = DateTime::parse_from_rfc3339(&updated_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        Ok(DownloadRecord {
            id: row.get(0)?,
            url: row.get(1)?,
            filename: row.get(2)?,
            save_path: row.get(3)?,
            category: DownloadCategory::from_str_lossy(&category_str),
            total_bytes: total_bytes.map(|v| v.max(0) as u64),
            downloaded_bytes: downloaded_bytes.max(0) as u64,
            status: DownloadStatus::from_str_lossy(&status_str),
            etag: row.get(8)?,
            last_modified: row.get(9)?,
            supports_range: supports_range != 0,
            error_message: row.get(11)?,
            created_at,
            updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(id: &str) -> DownloadRecord {
        let now = Utc::now();
        DownloadRecord {
            id: id.to_string(),
            url: "https://example.com/archive.zip".to_string(),
            filename: "archive.zip".to_string(),
            save_path: "C:/Downloads/archive.zip".to_string(),
            category: DownloadCategory::from_filename("archive.zip"),
            total_bytes: Some(1024),
            downloaded_bytes: 256,
            status: DownloadStatus::Paused,
            etag: Some("\"v1\"".to_string()),
            last_modified: Some("Wed, 21 Oct 2015 07:28:00 GMT".to_string()),
            supports_range: true,
            error_message: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn test_category_from_filename() {
        assert_eq!(DownloadCategory::from_filename("clip.mp4"), DownloadCategory::Video);
        assert_eq!(DownloadCategory::from_filename("report.PDF"), DownloadCategory::Document);
        assert_eq!(DownloadCategory::from_filename("bundle.7z"), DownloadCategory::Archive);
        assert_eq!(DownloadCategory::from_filename("track.mp3"), DownloadCategory::Audio);
        assert_eq!(DownloadCategory::from_filename("setup.exe"), DownloadCategory::Software);
        assert_eq!(DownloadCategory::from_filename("data.unknown"), DownloadCategory::Other);
    }

    #[test]
    fn test_category_subfolder_names() {
        assert_eq!(DownloadCategory::Video.subfolder_name(), "Video");
        assert_eq!(DownloadCategory::Reel.subfolder_name(), "Reels");
        assert_eq!(DownloadCategory::Document.subfolder_name(), "Documents");
        assert_eq!(DownloadCategory::Archive.subfolder_name(), "Compressed");
        assert_eq!(DownloadCategory::Audio.subfolder_name(), "Music");
        assert_eq!(DownloadCategory::Software.subfolder_name(), "Programs");
        assert_eq!(DownloadCategory::Other.subfolder_name(), "General");
    }

    #[test]
    fn test_upsert_get_list_and_update_status() {
        let storage = Storage::open_in_memory().unwrap();
        let rec = sample_record("dl-1");
        storage.upsert_download(&rec).unwrap();

        let fetched = storage.get_download("dl-1").unwrap().unwrap();
        assert_eq!(fetched.filename, "archive.zip");
        assert_eq!(fetched.category, DownloadCategory::Archive);
        assert_eq!(fetched.status, DownloadStatus::Paused);

        storage
            .update_status("dl-1", DownloadStatus::Completed, 1024, None)
            .unwrap();
        let updated = storage.get_download("dl-1").unwrap().unwrap();
        assert_eq!(updated.status, DownloadStatus::Completed);
        assert_eq!(updated.downloaded_bytes, 1024);

        let all = storage.list_downloads().unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn test_segments_save_get_and_cascade_delete() {
        let storage = Storage::open_in_memory().unwrap();
        let rec = sample_record("dl-2");
        storage.upsert_download(&rec).unwrap();

        let segments = vec![
            SegmentState {
                id: 0,
                start_byte: 0,
                end_byte: 511,
                downloaded_bytes: 512,
                completed: true,
            },
            SegmentState {
                id: 1,
                start_byte: 512,
                end_byte: 1023,
                downloaded_bytes: 128,
                completed: false,
            },
        ];

        storage.save_segments("dl-2", &segments).unwrap();
        let loaded = storage.get_segments("dl-2").unwrap();
        assert_eq!(loaded, segments);

        storage.delete_download("dl-2").unwrap();
        assert!(storage.get_download("dl-2").unwrap().is_none());
        assert!(storage.get_segments("dl-2").unwrap().is_empty());
    }
}

use crate::error::StorageError;
use crate::models::{
    AppSettings, Channel, Country, Favourite, PlaybackHistory, StreamAvailability, StreamSource,
    now_unix_secs,
};
use directories::ProjectDirs;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Local SQLite persistence for countries, channels, favourites, history, availability, and settings.
pub struct Storage {
    conn: Connection,
    db_path: PathBuf,
}

impl Storage {
    /// Opens (or creates) the platform-appropriate SQLite database for Voltrex TV.
    pub fn open_default() -> Result<Self, StorageError> {
        let dirs = ProjectDirs::from("com", "Voltrex Digital", "Voltrex TV")
            .ok_or(StorageError::MissingAppDirs)?;
        let data_dir = dirs.data_local_dir();
        std::fs::create_dir_all(data_dir)?;
        let db_path = data_dir.join("voltrex_tv.db");
        Self::open_path(&db_path)
    }

    pub fn open_path(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let mut storage = Self {
            conn,
            db_path: path.to_path_buf(),
        };
        storage.migrate()?;
        Ok(storage)
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn migrate(&mut self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS countries (
                code TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                capital TEXT,
                time_zone TEXT,
                channel_count INTEGER NOT NULL,
                has_channels INTEGER NOT NULL,
                flag_emoji TEXT NOT NULL,
                last_selected_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS channels (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                country_code TEXT NOT NULL,
                languages_json TEXT NOT NULL,
                categories_json TEXT NOT NULL,
                logo_url TEXT,
                sources_json TEXT NOT NULL,
                is_geo_blocked INTEGER NOT NULL,
                provider_id TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_channels_country ON channels(country_code);

            CREATE TABLE IF NOT EXISTS favourites (
                channel_id TEXT PRIMARY KEY,
                added_at INTEGER NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS country_favourites (
                country_code TEXT PRIMARY KEY,
                added_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playback_history (
                channel_id TEXT PRIMARY KEY,
                channel_name TEXT NOT NULL,
                country_code TEXT NOT NULL,
                watched_at INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_history_watched ON playback_history(watched_at DESC);

            CREATE TABLE IF NOT EXISTS stream_availability (
                channel_id TEXT PRIMARY KEY,
                status_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )?;
        Ok(())
    }

    pub fn upsert_countries(&mut self, countries: &[Country]) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO countries (code, name, capital, time_zone, channel_count, has_channels, flag_emoji, last_selected_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(code) DO UPDATE SET
                    name = excluded.name,
                    capital = excluded.capital,
                    time_zone = excluded.time_zone,
                    channel_count = excluded.channel_count,
                    has_channels = excluded.has_channels,
                    flag_emoji = excluded.flag_emoji",
            )?;
            for c in countries {
                stmt.execute(params![
                    c.code,
                    c.name,
                    c.capital,
                    c.time_zone,
                    c.channel_count,
                    i32::from(c.has_channels),
                    c.flag_emoji,
                    c.last_selected_at,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_countries(&self) -> Result<Vec<Country>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT code, name, capital, time_zone, channel_count, has_channels, flag_emoji, last_selected_at
             FROM countries ORDER BY name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Country {
                code: row.get(0)?,
                name: row.get(1)?,
                capital: row.get(2)?,
                time_zone: row.get(3)?,
                channel_count: row.get(4)?,
                has_channels: row.get::<_, i32>(5)? != 0,
                flag_emoji: row.get(6)?,
                last_selected_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn mark_country_selected(&self, code: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE countries SET last_selected_at = ?1 WHERE code = ?2",
            params![now_unix_secs(), code.to_ascii_uppercase()],
        )?;
        Ok(())
    }

    pub fn upsert_channels_for_country(
        &mut self,
        country_code: &str,
        channels: &[Channel],
    ) -> Result<(), StorageError> {
        let now = now_unix_secs();
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM channels WHERE country_code = ?1",
            params![country_code.to_ascii_uppercase()],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO channels (id, name, country_code, languages_json, categories_json, logo_url, sources_json, is_geo_blocked, provider_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    country_code = excluded.country_code,
                    languages_json = excluded.languages_json,
                    categories_json = excluded.categories_json,
                    logo_url = excluded.logo_url,
                    sources_json = excluded.sources_json,
                    is_geo_blocked = excluded.is_geo_blocked,
                    provider_id = excluded.provider_id,
                    updated_at = excluded.updated_at",
            )?;
            for ch in channels {
                let langs = serde_json::to_string(&ch.languages)?;
                let cats = serde_json::to_string(&ch.categories)?;
                let srcs = serde_json::to_string(&ch.sources)?;
                stmt.execute(params![
                    ch.id,
                    ch.name,
                    ch.country_code,
                    langs,
                    cats,
                    ch.logo_url,
                    srcs,
                    i32::from(ch.is_geo_blocked),
                    ch.provider_id,
                    now,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_channels_for_country(&self, country_code: &str) -> Result<Vec<Channel>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, country_code, languages_json, categories_json, logo_url, sources_json, is_geo_blocked, provider_id
             FROM channels WHERE country_code = ?1 ORDER BY name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map(params![country_code.to_ascii_uppercase()], |row| {
            let langs_json: String = row.get(3)?;
            let cats_json: String = row.get(4)?;
            let srcs_json: String = row.get(6)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                langs_json,
                cats_json,
                row.get::<_, Option<String>>(5)?,
                srcs_json,
                row.get::<_, i32>(7)? != 0,
                row.get::<_, String>(8)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (id, name, cc, lj, cj, logo_url, sj, geo, pid) = r?;
            let languages: Vec<String> = serde_json::from_str(&lj).unwrap_or_default();
            let categories: Vec<String> = serde_json::from_str(&cj).unwrap_or_default();
            let sources: Vec<StreamSource> = serde_json::from_str(&sj).unwrap_or_default();
            out.push(Channel {
                id,
                name,
                country_code: cc,
                languages,
                categories,
                logo_url,
                sources,
                is_geo_blocked: geo,
                provider_id: pid,
            });
        }
        Ok(out)
    }

    pub fn load_channels_by_ids(&self, ids: &[String]) -> Result<Vec<Channel>, StorageError> {
        let mut out = Vec::new();
        let mut stmt = self.conn.prepare(
            "SELECT id, name, country_code, languages_json, categories_json, logo_url, sources_json, is_geo_blocked, provider_id
             FROM channels WHERE id = ?1",
        )?;
        for id in ids {
            let row = stmt
                .query_row(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, i32>(7)? != 0,
                        row.get::<_, String>(8)?,
                    ))
                })
                .optional()?;
            if let Some((id, name, cc, lj, cj, logo_url, sj, geo, pid)) = row {
                out.push(Channel {
                    id,
                    name,
                    country_code: cc,
                    languages: serde_json::from_str(&lj).unwrap_or_default(),
                    categories: serde_json::from_str(&cj).unwrap_or_default(),
                    logo_url,
                    sources: serde_json::from_str(&sj).unwrap_or_default(),
                    is_geo_blocked: geo,
                    provider_id: pid,
                });
            }
        }
        Ok(out)
    }

    pub fn load_favourite_ids(&self) -> Result<HashSet<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT channel_id FROM favourites ORDER BY sort_order ASC, added_at DESC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut set = HashSet::new();
        for r in rows {
            set.insert(r?);
        }
        Ok(set)
    }

    pub fn load_favourites(&self) -> Result<Vec<Favourite>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT channel_id, added_at, sort_order FROM favourites ORDER BY sort_order ASC, added_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Favourite {
                channel_id: row.get(0)?,
                added_at: row.get(1)?,
                sort_order: row.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn toggle_favourite(&self, channel_id: &str) -> Result<bool, StorageError> {
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT channel_id FROM favourites WHERE channel_id = ?1",
                params![channel_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_some() {
            self.conn.execute(
                "DELETE FROM favourites WHERE channel_id = ?1",
                params![channel_id],
            )?;
            Ok(false)
        } else {
            self.conn.execute(
                "INSERT INTO favourites (channel_id, added_at, sort_order) VALUES (?1, ?2, 0)",
                params![channel_id, now_unix_secs()],
            )?;
            Ok(true)
        }
    }

    pub fn load_favourite_country_codes(&self) -> Result<HashSet<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT country_code FROM country_favourites ORDER BY added_at DESC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut set = HashSet::new();
        for r in rows {
            set.insert(r?);
        }
        Ok(set)
    }

    pub fn toggle_country_favourite(&self, country_code: &str) -> Result<bool, StorageError> {
        let code = country_code.trim().to_ascii_uppercase();
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT country_code FROM country_favourites WHERE country_code = ?1",
                params![code],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_some() {
            self.conn.execute(
                "DELETE FROM country_favourites WHERE country_code = ?1",
                params![code],
            )?;
            Ok(false)
        } else {
            self.conn.execute(
                "INSERT INTO country_favourites (country_code, added_at) VALUES (?1, ?2)",
                params![code, now_unix_secs()],
            )?;
            Ok(true)
        }
    }

    pub fn record_playback_history(&self, channel: &Channel) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO playback_history (channel_id, channel_name, country_code, watched_at, duration_secs)
             VALUES (?1, ?2, ?3, ?4, 0)
             ON CONFLICT(channel_id) DO UPDATE SET
                channel_name = excluded.channel_name,
                country_code = excluded.country_code,
                watched_at = excluded.watched_at",
            params![channel.id, channel.name, channel.country_code, now_unix_secs()],
        )?;
        Ok(())
    }

    pub fn load_recent_history(&self, limit: usize) -> Result<Vec<PlaybackHistory>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT channel_id, channel_name, country_code, watched_at, duration_secs
             FROM playback_history ORDER BY watched_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PlaybackHistory {
                channel_id: row.get(0)?,
                channel_name: row.get(1)?,
                country_code: row.get(2)?,
                watched_at: row.get(3)?,
                duration_secs: row.get::<_, i64>(4)?.max(0) as u64,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn set_availability(
        &self,
        channel_id: &str,
        availability: &StreamAvailability,
    ) -> Result<(), StorageError> {
        let json = serde_json::to_string(availability)?;
        self.conn.execute(
            "INSERT INTO stream_availability (channel_id, status_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(channel_id) DO UPDATE SET
                status_json = excluded.status_json,
                updated_at = excluded.updated_at",
            params![channel_id, json, now_unix_secs()],
        )?;
        Ok(())
    }

    pub fn load_availability_map(&self) -> Result<HashMap<String, StreamAvailability>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT channel_id, status_json FROM stream_availability")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = HashMap::new();
        for r in rows {
            let (id, json) = r?;
            if let Ok(avail) = serde_json::from_str::<StreamAvailability>(&json) {
                map.insert(id, avail);
            }
        }
        Ok(map)
    }

    pub fn load_settings(&self) -> Result<AppSettings, StorageError> {
        let val: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match val {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), StorageError> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO kv_store (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn set_last_sync_timestamp(&self, ts: i64) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO kv_store (key, value) VALUES ('last_sync_at', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![ts.to_string()],
        )?;
        Ok(())
    }

    pub fn get_last_sync_timestamp(&self) -> Result<Option<i64>, StorageError> {
        let val: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = 'last_sync_at'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(val.and_then(|s| s.parse::<i64>().ok()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{StreamSourceKind};

    #[test]
    fn preserves_favourites_across_channel_refresh() {
        let temp_dir = std::env::temp_dir().join(format!("voltrex_test_{}", std::process::id()));
        let db_path = temp_dir.join("test.db");
        let _ = std::fs::remove_file(&db_path);

        let mut storage = Storage::open_path(&db_path).expect("open db");
        let ch = Channel {
            id: "nanoid_123".to_string(),
            name: "Test TV".to_string(),
            country_code: "US".to_string(),
            languages: vec!["eng".to_string()],
            categories: vec!["news".to_string()],
            logo_url: None,
            sources: vec![StreamSource {
                url: "https://example.com/live.m3u8".to_string(),
                kind: StreamSourceKind::Hls,
                priority: 0,
                label: "HLS #1".to_string(),
            }],
            is_geo_blocked: false,
            provider_id: "tv-garden".to_string(),
        };

        storage
            .upsert_channels_for_country("US", std::slice::from_ref(&ch))
            .unwrap();
        assert!(storage.toggle_favourite("nanoid_123").unwrap());

        // Simulate metadata refresh replacing country channels
        storage
            .upsert_channels_for_country("US", std::slice::from_ref(&ch))
            .unwrap();
        let favs = storage.load_favourite_ids().unwrap();
        assert!(favs.contains("nanoid_123"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

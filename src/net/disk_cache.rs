/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use log::error;
use prax_query::dialect::Sqlite;
use prax_query::filter::{Filter, FilterValue};
use prax_sqlite::rusqlite::{Connection, Row, params};
use satellite_macros::MallocSizeOf;
use tokio::sync::{Mutex as TokioMutex, RwLock as TokioRwLock};

use crate::config::pref;
use crate::net::http_cache::{
    CacheEntry, CacheKey, CachedResource, HttpCacheAssignment, MemoryCacheLifecycle,
};
use crate::storage::shared::sqlite_params;
use crate::url::ServoUrl;

#[derive(MallocSizeOf)]
pub(crate) struct DiskCacheMetadata {
    key: CacheKey,
    /// The size of the serialization or the exact size from the cache metadata.
    size: usize,
}

impl DiskCacheMetadata {
    /// Returns `None` if the row is corrupt.
    fn from_row(row: &Row) -> Option<Self> {
        let url: String = row.get("key").ok()?;
        // SQLite integers are signed, and a size is never negative.
        let size: i64 = row.get("size").ok()?;
        Some(Self {
            key: CacheKey::from_url(ServoUrl::parse(&url).ok()?),
            size: size.try_into().ok()?,
        })
    }
}

/// This data structure will be per [`HttpCacheAssignment`]. Currently, we only store HttpCacheAssignment::Public and otherwise return zero.
/// As this data structure stores the state of the cache, if other instances share the same sqlite database, special care has to be taken
/// to ensure conistency.
#[derive(MallocSizeOf)]
struct DiskCacheInner {
    entries: VecDeque<DiskCacheMetadata>,
    size: usize,
    #[ignore_malloc_size_of = "Find a better way"]
    db: Connection,
    cache_assignment: HttpCacheAssignment,
}

#[derive(MallocSizeOf)]
/// A struct representing the disk cache.
pub(crate) struct DiskCache {
    path: PathBuf,
    max_size: usize,
    // the non constant data.
    inner: TokioMutex<DiskCacheInner>,
}

/// The table that holds cached responses.
const TABLE: &str = "disk_cache";

/// The most keys to delete in one statement. SQLite allows 32766 parameters.
const MAX_KEYS_PER_DELETE: usize = 1000;

fn create_table(db: &Connection) -> prax_sqlite::rusqlite::Result<usize> {
    let query = format!(
        "CREATE TABLE IF NOT EXISTS {TABLE} (
            key TEXT NOT NULL PRIMARY KEY,
            data BLOB NOT NULL,
            size INTEGER NOT NULL,
            insertion_timestamp INTEGER NOT NULL
        )"
    );
    db.execute(&query, ())
}

fn delete_rows(db: &Connection, keys: &[CacheKey]) -> prax_sqlite::rusqlite::Result<()> {
    for keys in keys.chunks(MAX_KEYS_PER_DELETE) {
        let keys = keys
            .iter()
            .map(|key| FilterValue::String(key.as_ref().to_owned()))
            .collect();
        let (condition, values) = Filter::In("key".into(), keys).to_sql(0, &Sqlite);
        db.execute(
            &format!("DELETE FROM {TABLE} WHERE {condition}"),
            sqlite_params(&values),
        )?;
    }
    Ok(())
}

/// Reads the metadata of every stored response, oldest first. A table with a corrupt row is
/// emptied, because its contents are only a cache.
fn load_entries(db: &Connection) -> prax_sqlite::rusqlite::Result<VecDeque<DiskCacheMetadata>> {
    let entries = db
        .prepare(&format!(
            "SELECT key, size FROM {TABLE} ORDER BY insertion_timestamp, rowid"
        ))?
        .query_map((), |row| Ok(DiskCacheMetadata::from_row(row)))?
        .collect::<Result<Option<VecDeque<_>>, _>>()?;
    if let Some(entries) = entries {
        return Ok(entries);
    }
    error!("Clearing the disk cache because it has a corrupt row");
    db.execute(&format!("DELETE FROM {TABLE}"), ())?;
    Ok(VecDeque::new())
}

/// Get the storage path out of `network_http_disk_cache` preference and `temporary_storage` option.
fn storage_dir() -> Option<PathBuf> {
    let disk_storage_path = pref!(network_http_disk_cache);
    match (
        crate::config::opts::get().temporary_storage,
        disk_storage_path.is_empty(),
    ) {
        (false, false) => Some(disk_storage_path.into()),
        (true, true) => {
            let tmp_dir = tempfile::tempdir().unwrap();
            let mut path = tmp_dir.path().to_path_buf();
            path.set_file_name("cache.sqlite3");
            Some(path)
        },
        (true, false) => {
            error!(
                "Temporary storage cannot be set with explicit disk storage path. Disabling http_disk_cache"
            );
            None
        },
        (false, true) => None,
    }
}

impl DiskCache {
    /// Creates a new [`DiskCache`] if the preference if set.
    /// Creates the sqlite table if it does not exist and starts the db connection.
    /// TODO: Implement WAL and other sqlite pragma.
    pub(crate) fn new(
        cache_assignment: HttpCacheAssignment,
    ) -> (Option<Arc<DiskCache>>, MemoryCacheLifecycle) {
        // For private browsing we currently do not want to store any disk cache.
        let disk_cache_path = storage_dir();

        if let Some(disk_cache_path) = disk_cache_path &&
            cache_assignment == HttpCacheAssignment::Public
        {
            let Ok(max_disk_cache_size) = pref!(network_http_disk_cache_size).try_into() else {
                return (None, MemoryCacheLifecycle::empty());
            };

            let Ok(db) = Connection::open(&disk_cache_path) else {
                error!("Could not open disk cache database");
                return (None, MemoryCacheLifecycle::empty());
            };

            let _ = db.execute("PRAGMA journal_mode = WAL;", ());
            if let Err(e) = create_table(&db) {
                error!("Could not create table. DB Error {:?}", e);
                return (None, MemoryCacheLifecycle::empty());
            }

            let entries = match load_entries(&db) {
                Ok(entries) => entries,
                Err(e) => {
                    error!("Could not get disk data. DB Error {:?}", e);
                    return (None, MemoryCacheLifecycle::empty());
                },
            };
            let size = entries.iter().map(|entry| entry.size).sum();
            let inner = DiskCacheInner {
                entries,
                size,
                db,
                cache_assignment,
            };
            let disk_cache_data = std::sync::Arc::new(DiskCache {
                inner: TokioMutex::new(inner),
                path: disk_cache_path,
                max_size: max_disk_cache_size,
            });

            (
                Some(disk_cache_data.clone()),
                MemoryCacheLifecycle {
                    disk_cache: Some(disk_cache_data),
                },
            )
        } else {
            (None, MemoryCacheLifecycle::empty())
        }
    }

    /// Restores a cache entry from the disk if it exists.
    /// Deletes the entry from the disk cache
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn get(&self, key: CacheKey) -> Option<Arc<TokioRwLock<Vec<CachedResource>>>> {
        let bytes = {
            // we lock the metadata before we update the sqlite database so that
            // the database and metadata are consistent when this lock is released.
            let mut inner = self.inner.lock().await;
            let (bytes, new_size) = {
                let _span = crate::profile_traits::trace_span!("query disk cache").entered();
                let query = format!("SELECT data FROM {TABLE} WHERE key = ?1");
                let delete = format!("DELETE FROM {TABLE} WHERE key = ?1");

                let mut st = inner.db.prepare(query.as_str()).ok()?;
                let data: Vec<u8> = st
                    .query_one(params![key.as_ref()], |row| row.get("data"))
                    .ok()?;

                if inner
                    .db
                    .execute(delete.as_str(), params![key.as_ref()])
                    .is_err()
                {
                    error!("Could not delete cached data from disk");
                    return None;
                }

                (data, self.get_disk_cache_total_size(&inner.db))
            };

            {
                // update the metadata
                let entry_index = inner
                    .entries
                    .iter()
                    .position(|metadata| metadata.key == key);
                if let Some(entry_index) = entry_index {
                    inner.entries.remove(entry_index);
                }
                if let Some(new_size) = new_size {
                    inner.size = new_size;
                } else {
                    error!("Could not get disk cache size");
                }
            }
            bytes
        };
        let _span = crate::profile_traits::trace_span!("deserialize cache request").entered();
        let Ok(value) = postcard::from_bytes(&bytes) else {
            error!("Could not deserialize cached resource");
            return None;
        };
        let deserialized_vec_cached_response = std::sync::Arc::new(TokioRwLock::new(value));

        Some(deserialized_vec_cached_response)
    }

    /// Stores a [`CacheEntry`]` to disk.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn store(&self, key: CacheKey, entry: CacheEntry) {
        let entry = entry.read().await;
        let data_to_serialize: Vec<&CachedResource> = entry
            .iter()
            .filter(|cached_resource| cached_resource.is_done())
            .collect();
        let Ok(data) = postcard::to_stdvec(&*data_to_serialize) else {
            error!("Could not deserialize value");
            return;
        };

        {
            let mut inner = self.inner.lock().await;
            let data_size = data.len();

            // Storing it would evict every entry, itself included. An older
            // response for the key must not stay behind either.
            if data_size > self.max_size {
                if let Err(e) = delete_rows(&inner.db, std::slice::from_ref(&key)) {
                    error!("Could not delete outdated cache data. Error {}", e);
                    return;
                }
                inner.entries.retain(|metadata| metadata.key != key);
                if let Some(new_cache_size) = self.get_disk_cache_total_size(&inner.db) {
                    inner.size = new_cache_size;
                }
                return;
            }

            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let query = format!(
                "INSERT INTO {TABLE} (key, data, size, insertion_timestamp)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (key) DO UPDATE SET
                     data = excluded.data,
                     size = excluded.size,
                     insertion_timestamp = excluded.insertion_timestamp"
            );

            if let Err(e) = inner.db.execute(
                query.as_str(),
                params![
                    key.as_ref(),
                    data,
                    data_size as u32,
                    i64::try_from(timestamp).unwrap_or(i64::MAX)
                ],
            ) {
                error!("Could not insert cache data. Error {}", e);
                return;
            }
            inner.entries.retain(|metadata| metadata.key != key);
            inner.entries.push_back(DiskCacheMetadata {
                key,
                size: data_size,
            });
            if let Some(new_cache_size) = self.get_disk_cache_total_size(&inner.db) {
                inner.size = new_cache_size;
            }
        }
        self.delete_until_cache_size().await;
    }

    /// Deletes the oldest data from the cache until the size is <= max_size
    #[satellite_macros::instrument(skip(self))]
    async fn delete_until_cache_size(&self) {
        let mut inner = self.inner.lock().await;
        let mut size = inner.size;
        let mut keys_to_delete = vec![];
        for metadata in &inner.entries {
            if size <= self.max_size {
                break;
            }
            size = size.saturating_sub(metadata.size);
            keys_to_delete.push(metadata.key.clone());
        }

        // The metadata is kept if this fails, so that the next call tries again.
        if let Err(e) = delete_rows(&inner.db, &keys_to_delete) {
            error!("Could not delete old disk cache entries. Error {}", e);
            return;
        }
        inner.entries.drain(..keys_to_delete.len());
        inner.size = size;
    }

    /// Queries the current disk cache size from the sql database.
    #[satellite_macros::instrument(skip(self))]
    fn get_disk_cache_total_size(&self, conn: &Connection) -> Option<usize> {
        let size = format!("SELECT SUM(size) FROM {TABLE}");
        let Ok(mut st) = conn.prepare(size.as_str()) else {
            return None;
        };

        // According to the sqlite documentation we will return NULL on an empty table.
        let query_result = st.query_one((), |row| {
            Ok(row
                .get::<_, i64>(0)
                .ok()
                .and_then(|size| usize::try_from(size).ok())
                .unwrap_or(0))
        });
        if let Err(query_result) = query_result {
            error!("Could nto get new sum size {}", query_result);
            None
        } else {
            query_result.ok()
        }
    }

    /// Clears the disk cache.
    /// Should only be called in sync context and will panic.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) fn clear(&self) {
        let mut inner = self.inner.blocking_lock();
        let query = format!("DELETE FROM {TABLE}");
        if inner.db.execute(query.as_str(), ()).is_err() {
            error!("Could not clear disk cache");
            return;
        }
        inner.entries.clear();
        inner.size = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cache in memory. An entry without resources takes one byte in it.
    fn cache(max_size: usize) -> DiskCache {
        let db = Connection::open_in_memory().unwrap();
        create_table(&db).unwrap();
        DiskCache {
            path: PathBuf::new(),
            max_size,
            inner: TokioMutex::new(DiskCacheInner {
                entries: VecDeque::new(),
                size: 0,
                db,
                cache_assignment: HttpCacheAssignment::Public,
            }),
        }
    }

    fn key(url: &str) -> CacheKey {
        CacheKey::from_url(ServoUrl::parse(url).unwrap())
    }

    fn entry() -> CacheEntry {
        Arc::new(TokioRwLock::new(vec![]))
    }

    /// Adds a row behind the back of the cache, inserted at timestamp 0.
    async fn insert_row(cache: &DiskCache, key: &str, size: i64) {
        let inner = cache.inner.lock().await;
        inner
            .db
            .execute(
                "INSERT INTO disk_cache VALUES (?1, x'FF', ?2, 0)",
                params![key, size],
            )
            .unwrap();
    }

    async fn row_count(cache: &DiskCache) -> i64 {
        let inner = cache.inner.lock().await;
        inner
            .db
            .query_row("SELECT COUNT(*) FROM disk_cache", (), |row| row.get(0))
            .unwrap()
    }

    #[tokio::test]
    async fn get_takes_the_stored_entry_out_of_the_cache() {
        let cache = cache(10);
        let quoted = "https://example.com/it's";
        cache.store(key(quoted), entry()).await;
        cache.store(key("https://example.com/other"), entry()).await;

        assert!(cache.get(key("https://example.com/absent")).await.is_none());
        assert!(cache.get(key(quoted)).await.is_some());
        assert!(cache.get(key(quoted)).await.is_none());
        assert_eq!(row_count(&cache).await, 1);
        assert_eq!(cache.inner.lock().await.size, 1);
    }

    #[tokio::test]
    async fn storing_a_key_again_replaces_its_row() {
        let cache = cache(10);
        insert_row(&cache, "https://example.com/", 7).await;
        cache.store(key("https://example.com/"), entry()).await;
        let row: (Vec<u8>, i64, i64) = cache
            .inner
            .lock()
            .await
            .db
            .query_one(
                "SELECT data, size, insertion_timestamp FROM disk_cache",
                (),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        cache.store(key("https://example.com/"), entry()).await;
        assert_eq!(cache.inner.lock().await.entries.len(), 1);
        assert_eq!((row.0, row.1), (vec![0], 1));
        assert!(row.2 > 0);
        assert_eq!(cache.inner.lock().await.size, 1);
    }

    #[tokio::test]
    async fn the_oldest_entries_over_the_maximum_size_are_deleted() {
        let cache = cache(3);
        for path in ["a", "b", "c"] {
            cache
                .store(key(&format!("https://example.com/{path}")), entry())
                .await;
        }
        assert_eq!(row_count(&cache).await, 3);

        let cache = DiskCache {
            max_size: 1,
            ..cache
        };
        cache.delete_until_cache_size().await;
        assert_eq!(row_count(&cache).await, 1);
        assert_eq!(cache.inner.lock().await.size, 1);
        assert!(cache.get(key("https://example.com/c")).await.is_some());
    }

    #[tokio::test]
    async fn eviction_stops_when_no_entries_are_left() {
        let cache = cache(1);
        cache.inner.lock().await.size = 5;
        cache.delete_until_cache_size().await;
    }

    #[tokio::test]
    async fn evicting_an_entry_larger_than_the_total_size_leaves_zero() {
        let cache = cache(1);
        {
            let mut inner = cache.inner.lock().await;
            inner.entries.push_back(DiskCacheMetadata {
                key: key("https://example.com/"),
                size: 9,
            });
            inner.size = 5;
        }
        cache.delete_until_cache_size().await;
        assert_eq!(cache.inner.lock().await.size, 0);
    }

    #[tokio::test]
    async fn stored_rows_are_loaded_oldest_first() {
        let cache = cache(10);
        insert_row(&cache, "https://example.com/b", 2).await;
        insert_row(&cache, "https://example.com/a", 3).await;
        let inner = cache.inner.lock().await;
        inner
            .db
            .execute(
                "UPDATE disk_cache SET insertion_timestamp = 1 WHERE size = 2",
                (),
            )
            .unwrap();
        let entries = load_entries(&inner.db).unwrap();
        let entries: Vec<_> = entries
            .iter()
            .map(|entry| (entry.key.as_ref(), entry.size))
            .collect();
        assert_eq!(
            entries,
            [("https://example.com/a", 3), ("https://example.com/b", 2)]
        );
    }

    #[tokio::test]
    async fn more_keys_than_sqlite_has_parameters_can_be_deleted() {
        let cache = cache(10);
        insert_row(&cache, "https://example.com/last", 1).await;
        let mut keys = vec![key("https://example.com/absent"); 40_000];
        keys.push(key("https://example.com/last"));
        delete_rows(&cache.inner.lock().await.db, &keys).unwrap();
        assert_eq!(row_count(&cache).await, 0);
    }

    #[tokio::test]
    async fn an_entry_over_the_maximum_size_only_removes_its_own_row() {
        let cache = cache(10);
        cache.store(key("https://example.com/a"), entry()).await;
        cache.store(key("https://example.com/b"), entry()).await;
        let cache = DiskCache {
            max_size: 0,
            ..cache
        };
        cache.store(key("https://example.com/a"), entry()).await;

        let inner = cache.inner.lock().await;
        let rows = load_entries(&inner.db).unwrap();
        for entries in [&rows, &inner.entries] {
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].key, key("https://example.com/b"));
        }
        assert_eq!(inner.size, 1);
    }

    #[test]
    fn metadata_is_kept_when_rows_cannot_be_deleted() {
        let cache = cache(0);
        {
            let mut inner = cache.inner.blocking_lock();
            inner.entries.push_back(DiskCacheMetadata {
                key: key("https://example.com/"),
                size: 1,
            });
            inner.size = 1;
            inner.db.execute("DROP TABLE disk_cache", ()).unwrap();
        }
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(cache.delete_until_cache_size());
        cache.clear();
        let inner = cache.inner.blocking_lock();
        assert_eq!((inner.entries.len(), inner.size), (1, 1));
    }

    #[tokio::test]
    async fn a_corrupt_row_empties_the_cache() {
        for (url, size) in [("not a url", 1), ("https://example.com/b", -1)] {
            let cache = cache(10);
            insert_row(&cache, "https://example.com/a", 2).await;
            insert_row(&cache, url, size).await;
            assert!(
                load_entries(&cache.inner.lock().await.db)
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(row_count(&cache).await, 0);
        }
    }

    #[test]
    fn clear_deletes_every_entry() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let cache = cache(10);
        runtime.block_on(cache.store(key("https://example.com/"), entry()));
        cache.clear();
        assert_eq!(runtime.block_on(row_count(&cache)), 0);
        assert_eq!(cache.inner.blocking_lock().size, 0);
    }
}

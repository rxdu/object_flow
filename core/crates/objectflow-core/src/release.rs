//! An engine release, and a store's upgrade from the release before it
//! (`storage-schema.md` §12, ADR-0177): the releases this core knows, each
//! with the releases it upgrades from and its migration, and the step that
//! carries a store through them, one transaction a release.

use std::path::Path;

use crate::db::{Behavior, Connection, OptionalExtension, Transaction, params};

use crate::model::OPERATOR;
use crate::store::{BUILTINS, StoreError, next_counter, release_fingerprint};
use crate::value::timestamp_text;

/// This core's release, which every store it creates or upgrades records.
pub const RELEASE: &str = BUILTINS;

/// What a release changes in a store, and how a store comes to it.
#[derive(Debug)]
pub struct Release {
    pub name: &'static str,
    /// The releases a store may be at for this one's migration to run.
    pub from: &'static [&'static str],
    /// The store's own schema and built-ins as this release creates them
    /// (`release_fingerprint`), which a change to either without a new
    /// release fails (ADR-0177 decision 1); empty for a release before the
    /// registry, which no store is upgraded to.
    pub fingerprint: &'static str,
    /// What it changes, in a sentence for the upgrade's report.
    pub changes: &'static str,
    /// Whether its built-in types or standard metrics differ from the
    /// release before, which the installed flows are re-recorded under
    /// (§12 step 3, not built: ADR-0177 decision 6).
    pub builtins_changed: bool,
    /// Its migration of the store's own tables and the tables of its types,
    /// at the time given.
    pub migrate: fn(&Transaction<'_>, i64) -> Result<(), StoreError>,
}

/// The releases, oldest first, the last this core's.
pub const RELEASES: &[Release] = &[
    Release {
        name: "objectflow-core 0.1.0",
        from: &[],
        fingerprint: "",
        changes: "the core's first release, which recorded its release only with version 0",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.2.0",
        from: &["objectflow-core 0.1.0"],
        fingerprint: "sha256:838cef222b85c1034a8f86e146c9c4286cd94138d4ff1b769189ed44c9bc4f2c",
        changes: "the store records its engine release in of_engine_release, and every operation reads it, so no copy of an earlier release serves it once upgraded",
        builtins_changed: false,
        migrate: release_table,
    },
    Release {
        name: "objectflow-core 0.3.0",
        from: &["objectflow-core 0.2.0"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "the store records each restore of a copy in of_restore, so a restored store hands out no id, position or number its copy never saw, and refuses a cursor from the gap (ADR-0207); and each interval a later commit deleted or moved in of_interval_retraction, which the intervals export retracts (ADR-0205 decision 9)",
        builtins_changed: false,
        migrate: restore_table,
    },
    Release {
        name: "objectflow-core 0.4.0",
        from: &["objectflow-core 0.3.0"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "nothing in the store's own tables or its built-ins, which are 0.3.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.5.0",
        from: &["objectflow-core 0.4.0"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "nothing in the store's own tables or its built-ins, which are 0.4.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.5.1",
        from: &["objectflow-core 0.5.0"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "nothing in the store's own tables or its built-ins, which are 0.5.0's: the step records the release alone; the objects made after it are given UUIDv7s",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.5.2",
        from: &["objectflow-core 0.5.1"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "nothing in the store's own tables or its built-ins, which are 0.5.1's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.5.3",
        from: &["objectflow-core 0.5.2"],
        fingerprint: "sha256:6cf9647018a3ca76cdbe5728aca806b5d0c532d54f797a01e585b130683d94a2",
        changes: "nothing in the store's own tables or its built-ins, which are 0.5.2's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.6.0",
        from: &["objectflow-core 0.5.3"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "each event names the batch its request came in, by the batch's first event, and each attempt row of a refused batch's request its index there (ADR-0228)",
        builtins_changed: false,
        migrate: batch_columns,
    },
    Release {
        name: "objectflow-core 0.7.0",
        from: &["objectflow-core 0.6.0"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "nothing in the store's own tables or its built-ins, which are 0.6.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.8.0",
        from: &["objectflow-core 0.7.0"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "nothing in the store's own tables or its built-ins, which are 0.7.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.9.0",
        from: &["objectflow-core 0.8.0"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "nothing in the store's own tables or its built-ins, which are 0.8.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.10.0",
        from: &["objectflow-core 0.9.0"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "nothing in the store's own tables or its built-ins, which are 0.9.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.11.0",
        from: &["objectflow-core 0.10.0"],
        fingerprint: "sha256:0503a5d115eadbfbe1726334f900c1242587309468d58799cb084abd20d8143a",
        changes: "nothing in the store's own tables or its built-ins, which are 0.10.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.12.0",
        from: &["objectflow-core 0.11.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "an object's events are indexed by their position, where the index by their sequence repeated the unique constraint's, so a page of an object's history reads its own events alone, oldest or newest first (ADR-0243)",
        builtins_changed: false,
        migrate: object_position_index,
    },
    Release {
        name: "objectflow-core 0.13.0",
        from: &["objectflow-core 0.12.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "the write index of each stored set and each end without a column a version renamed, which 0.12.0 and the releases before left under the old name, carried to the new, so `changed_since` of it reads the writes made before the rename (ADR-0246)",
        builtins_changed: false,
        migrate: renamed_write_index,
    },
    Release {
        name: "objectflow-core 0.14.0",
        from: &["objectflow-core 0.13.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.13.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.15.0",
        from: &["objectflow-core 0.14.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.14.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.16.0",
        from: &["objectflow-core 0.15.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.15.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.17.0",
        from: &["objectflow-core 0.16.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.16.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.18.0",
        from: &["objectflow-core 0.17.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.17.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.19.0",
        from: &["objectflow-core 0.18.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.18.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.20.0",
        from: &["objectflow-core 0.19.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.19.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.21.0",
        from: &["objectflow-core 0.20.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.20.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.22.0",
        from: &["objectflow-core 0.21.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.21.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.23.0",
        from: &["objectflow-core 0.22.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.22.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.24.0",
        from: &["objectflow-core 0.23.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.23.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.25.0",
        from: &["objectflow-core 0.24.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.24.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.26.0",
        from: &["objectflow-core 0.25.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.25.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.27.0",
        from: &["objectflow-core 0.26.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.26.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.28.0",
        from: &["objectflow-core 0.27.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.27.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.29.0",
        from: &["objectflow-core 0.28.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.28.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.30.0",
        from: &["objectflow-core 0.29.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.29.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.31.0",
        from: &["objectflow-core 0.30.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.30.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.32.0",
        from: &["objectflow-core 0.31.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.31.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.32.1",
        from: &["objectflow-core 0.32.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.32.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.32.2",
        from: &["objectflow-core 0.32.1"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.32.1's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.33.0",
        from: &["objectflow-core 0.32.2"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.32.2's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.33.1",
        from: &["objectflow-core 0.33.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.33.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.34.0",
        from: &["objectflow-core 0.33.1"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.33.1's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.35.0",
        from: &["objectflow-core 0.34.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "four standard metrics gain the version dimension their table gives them (D719), and nothing in the store's own tables: the step records the release alone and re-records no flow (ADR-0305)",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    Release {
        name: "objectflow-core 0.35.1",
        from: &["objectflow-core 0.35.0"],
        fingerprint: "sha256:d0f96b39a4fa49d8caee7600745e7235fc1694f79ca2a72063cde808a4a4d74e",
        changes: "nothing in the store's own tables or its built-ins, which are 0.35.0's: the step records the release alone",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
    // a guard reading a standard metric over a window answered not_run
    // on 0.35.1 and decides on 0.36.0, so no flow is re-recorded; the
    // fingerprint moves, now digesting each definition (ADR-0305)
    Release {
        name: "objectflow-core 0.36.0",
        from: &["objectflow-core 0.35.1"],
        fingerprint: "sha256:9a91a3606490f9b72e2245189fd728f76f4f2bf2878604aa214c4c7ebfbf273b",
        changes: "sixteen standard metrics window on their time, so a guard reading one over a window decides where 0.35.1 answered not_run, and nothing in the store's own tables: the step records the release alone and re-records no flow (ADR-0305)",
        builtins_changed: false,
        migrate: |_, _| Ok(()),
    },
];

/// 0.12.0 to 0.13.0: the write index of each stored set and each end without
/// a column a version renamed, which the publishes of 0.12.0 and before left
/// under the old name, so `changed_since` of the new name read no write made
/// before the rename (ADR-0246). Each version from the second, in order, so a
/// chain of renames is followed: each rename of such an attribute, and each
/// object whose type under that version the rename reaches, its row of the
/// old name written before the version's publish moved to the new name, or
/// dropped where the object holds a row of the new name, a later write's. A
/// row written after the publish is a later version's attribute of the old
/// name, and stays.
pub(crate) fn renamed_write_index(tx: &Transaction<'_>, _now: i64) -> Result<(), StoreError> {
    let versions: Vec<i64> = {
        let mut read =
            tx.prepare("SELECT version FROM of_declaration WHERE version >= 2 ORDER BY version")?;
        let rows = read.query_map([], |r| r.get::<_, i64>(0))?;
        rows.collect::<Result<_, _>>()?
    };
    for v in versions {
        let (Some(lib), Some(before)) = (
            crate::store::library_of(tx, v)?,
            crate::store::library_of(tx, v - 1)?,
        ) else {
            continue;
        };
        if lib.migration.renamed_attributes.is_empty() {
            continue;
        }
        // the version's publish, whose event every write before it precedes;
        // a version no publish installed, which no release records past the
        // first, renamed nothing
        let Some(published) = tx
            .query_row(
                "SELECT e.position FROM of_event e JOIN of_declaration d ON e.object_id = d.change_id \
                 WHERE d.version = ?1 AND e.transition = 'publish'",
                params![v],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
        else {
            continue;
        };
        for (owner, from, to) in &lib.migration.renamed_attributes {
            let ids: Vec<String> = {
                let mut read = tx.prepare(
                    "SELECT object_id FROM of_attribute_write WHERE attribute = ?1 AND position < ?2",
                )?;
                let rows = read.query_map(params![from, published], |r| r.get::<_, String>(0))?;
                rows.collect::<Result<_, _>>()?
            };
            for id in ids {
                let Some(now) = crate::store::read_type_of(tx, &id)? else {
                    continue;
                };
                // the type it was of under the version, its own moves read
                let moves: Vec<crate::store::Event> =
                    crate::store::read_events(tx, "object_id = ?1 AND source = 'migrated'", &id)?
                        .into_iter()
                        .filter(|e| e.payload.get("moved").is_some())
                        .collect();
                let then = crate::request::type_then(&moves, &now, v);
                // a rename the publish carried no write index of: a stored
                // set's, or an end's without a column, of a type of the
                // rename's family that held the old name before it
                let reached = lib.is_a(&then, owner)
                    && lib
                        .type_(&then)
                        .and_then(|t| t.attribute(to))
                        .is_some_and(|a| a.stored_set() || a.derived_end())
                    && before
                        .type_(&then)
                        .and_then(|t| t.attribute(from))
                        .is_some();
                if !reached {
                    continue;
                }
                let newer: i64 = tx.query_row(
                    "SELECT count(*) FROM of_attribute_write WHERE object_id = ?1 AND attribute = ?2",
                    params![id, to],
                    |r| r.get(0),
                )?;
                if newer > 0 {
                    tx.execute(
                        "DELETE FROM of_attribute_write WHERE object_id = ?1 AND attribute = ?2",
                        params![id, from],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE of_attribute_write SET attribute = ?3 WHERE object_id = ?1 AND attribute = ?2",
                        params![id, from, to],
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// 0.11.0 to 0.12.0: an object's events indexed by its object and their
/// position, the index of that name having repeated the unique constraint's
/// `(object_id, object_seq)`; built over the whole log, once (ADR-0243
/// decision 2).
fn object_position_index(tx: &Transaction<'_>, _now: i64) -> Result<(), StoreError> {
    tx.execute_batch(
        "DROP INDEX of_event_by_object; \
         CREATE INDEX of_event_by_object ON of_event (object_id, position);",
    )?;
    Ok(())
}

/// 0.5.3 to 0.6.0: the batch an event's request came in, none for every
/// event before, since no batch ran before this release; and a refused
/// batch's request's index on its attempt row, none before (ADR-0228
/// decisions 6 and 7).
fn batch_columns(tx: &Transaction<'_>, _now: i64) -> Result<(), StoreError> {
    tx.execute_batch(
        "ALTER TABLE of_event ADD COLUMN batch INTEGER; \
         ALTER TABLE of_attempt ADD COLUMN batch_index INTEGER;",
    )?;
    Ok(())
}

/// 0.2.0 to 0.3.0: the restore table, empty, since no store of 0.2.0 was
/// restored by this release (ADR-0207); the interval retractions, empty,
/// with the moved rows' cursor, since 0.2.0 retracted nothing it recorded
/// (ADR-0205 decision 9); and the release table's commit, unknown for the
/// releases before.
fn restore_table(tx: &Transaction<'_>, _now: i64) -> Result<(), StoreError> {
    tx.execute_batch(crate::store::RESTORE_TABLE)?;
    tx.execute_batch(crate::store::RETRACTION_TABLE)?;
    // the commit each release's build was made from, beside it (the audit's
    // durability U7)
    tx.execute_batch("ALTER TABLE of_engine_release ADD COLUMN commit_id TEXT;")?;
    Ok(())
}

/// 0.1.0 to 0.2.0: the release table, recording the release that created
/// the store, as version 0 names it, when its operator was installed.
fn release_table(tx: &Transaction<'_>, _now: i64) -> Result<(), StoreError> {
    tx.execute_batch(RELEASE_TABLE)?;
    tx.execute(
        "INSERT INTO of_engine_release (seq, release, installed_at, installed_by) \
         SELECT 1, d.builtins, COALESCE((SELECT recorded_at FROM of_event WHERE transition = 'install' \
         ORDER BY position LIMIT 1), d.published_at), ?1 FROM of_declaration d WHERE d.version = 0",
        params![OPERATOR],
    )?;
    Ok(())
}

/// The release table (`storage-schema.md` §6).
pub const RELEASE_TABLE: &str = "
CREATE TABLE of_engine_release (
  seq           INTEGER PRIMARY KEY,
  release       TEXT    NOT NULL,
  installed_at  TEXT    NOT NULL,
  installed_by  TEXT    NOT NULL
);
";

/// Whether a file that holds something holds a store: a SQLite database
/// with the store's declarations' table. A file that is no database, or is
/// another application's, does not, and is never made one.
pub fn holds_store(path: &Path) -> Result<bool, StoreError> {
    let conn = Connection::open_with_flags(path, crate::db::OpenFlags::READ_ONLY)?;
    match conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'of_declaration'",
        [],
        |r| r.get::<_, i64>(0),
    ) {
        Ok(n) => Ok(n > 0),
        Err(e) if e.is_not_a_database() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Whether a database file holds nothing at all, not a table: what a crash
/// while a store is made leaves, its header written and nothing committed,
/// which a start with `--create` makes a store of as it would an empty file
/// (the audit's durability W11). A file that is no database holds
/// something, and is said so elsewhere.
pub fn holds_nothing(path: &Path) -> Result<bool, StoreError> {
    let conn = Connection::open_with_flags(path, crate::db::OpenFlags::READ_ONLY)?;
    match conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
        r.get::<_, i64>(0)
    }) {
        Ok(n) => Ok(n == 0),
        Err(e) if e.is_not_a_database() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// The release a store's file is at, or none where it holds no store: the
/// last row of its release table, or, for a store of 0.1.0, which has none,
/// the release version 0 names.
pub fn store_release_at(path: &Path) -> Result<Option<String>, StoreError> {
    if !path.exists() {
        return Ok(None);
    }
    store_release(&crate::store::looking(path)?)
}

pub fn store_release(conn: &Connection) -> Result<Option<String>, StoreError> {
    let has = |table: &str| -> Result<bool, StoreError> {
        Ok(conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |r| r.get::<_, i64>(0),
        )? > 0)
    };
    if !has("of_declaration")? {
        return Ok(None);
    }
    if has("of_engine_release")? {
        return Ok(conn
            .query_row(
                "SELECT release FROM of_engine_release ORDER BY seq DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(conn
        .query_row(
            "SELECT builtins FROM of_declaration WHERE version = 0",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// The steps from a release to the last of `releases`, each a release whose
/// migration runs from the one before it; none where no chain reaches it,
/// a later release's store among them.
pub fn steps_from<'r>(from: &str, releases: &'r [Release]) -> Option<Vec<&'r Release>> {
    let target = releases.last()?.name;
    let mut at = from.to_string();
    let mut steps = Vec::new();
    while at != target {
        let next = releases.iter().find(|r| r.from.contains(&at.as_str()))?;
        if steps.len() > releases.len() {
            return None;
        }
        at = next.name.to_string();
        steps.push(next);
    }
    Some(steps)
}

/// What an upgrade did, or a dry run would (§12).
#[derive(Clone, Debug, PartialEq)]
pub struct UpgradeReport {
    pub from: String,
    pub to: String,
    /// Each release passed through, and what it changes.
    pub steps: Vec<(String, String)>,
    pub dry_run: bool,
    /// Whether the store was changed: never on a dry run, nor where it was
    /// at this release already.
    pub upgraded: bool,
    /// The restore it did, where the store was a copy (ADR-0207 decision
    /// 7).
    pub restored: Option<crate::store::Restore>,
}

/// `upgrade` (§12, ADR-0177): the store carried from its release to this
/// core's, through each release between, one transaction a release, each
/// running that release's migration, appending its row to the release
/// table and recording the operator's act as an `upgrade` event on the
/// operator; a dry run runs every step in one transaction and rolls it
/// back. Refused, as a value, where the file holds no store, the store is at
/// a release no chain leads from, the actor is no operator of the store, a
/// flow version the store records does not load with this release's loader
/// (the audit's durability U4), or a step changes the built-ins
/// (decision 6).
pub fn upgrade(
    path: &Path,
    now: i64,
    actor: &str,
    dry_run: bool,
) -> Result<Result<UpgradeReport, String>, StoreError> {
    upgrade_through(path, now, actor, dry_run, RELEASES)
}

pub fn upgrade_through(
    path: &Path,
    now: i64,
    actor: &str,
    dry_run: bool,
    releases: &[Release],
) -> Result<Result<UpgradeReport, String>, StoreError> {
    let Some(to) = releases.last().map(|r| r.name.to_string()) else {
        return Ok(Err("no release is known".into()));
    };
    let Some(from) = store_release_at(path)? else {
        return Ok(Err(format!("{} holds no store", path.display())));
    };
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL;",
    )?;
    conn.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    upgrade_on(&mut conn, from, to, now, actor, dry_run, releases)
}

/// The release a store on PostgreSQL is at, or none where its database
/// holds no store, as [`store_release_at`] reads a file's.
pub fn store_release_postgres(config: &crate::db::PgConfig) -> Result<Option<String>, StoreError> {
    store_release(&Connection::postgres_with(config)?)
}

/// `upgrade` of a store on PostgreSQL, through each release between, as a
/// file's is: the store's lock held for it, so no service writes beside
/// the upgrade, and refused where one holds it (ADR-0213; durability on
/// PostgreSQL 6).
pub fn upgrade_postgres(
    config: &crate::db::PgConfig,
    now: i64,
    actor: &str,
    dry_run: bool,
) -> Result<Result<UpgradeReport, String>, StoreError> {
    upgrade_postgres_through(config, now, actor, dry_run, RELEASES)
}

pub fn upgrade_postgres_through(
    config: &crate::db::PgConfig,
    now: i64,
    actor: &str,
    dry_run: bool,
    releases: &[Release],
) -> Result<Result<UpgradeReport, String>, StoreError> {
    let Some(to) = releases.last().map(|r| r.name.to_string()) else {
        return Ok(Err("no release is known".into()));
    };
    let mut conn = Connection::postgres_with(config)?;
    let Some(from) = store_release(&conn)? else {
        return Ok(Err(format!("{config:?} holds no store")));
    };
    let held: bool = conn.query_row(
        "SELECT pg_try_advisory_lock(hashtext('objectflow ' || current_schema()))",
        [],
        |r| r.get(0),
    )?;
    if !held {
        return Ok(Err(format!(
            "another service holds the store in {config:?}: stop it, or upgrade through it"
        )));
    }
    conn.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    upgrade_on(&mut conn, from, to, now, actor, dry_run, releases)
}

/// An upgrade on a store's connection, from the release it is at to the
/// last of those given, a file's or a PostgreSQL database's alike.
fn upgrade_on(
    conn: &mut Connection,
    from: String,
    to: String,
    now: i64,
    actor: &str,
    dry_run: bool,
    releases: &[Release],
) -> Result<Result<UpgradeReport, String>, StoreError> {
    let operator: Option<String> = conn
        .query_row(
            "SELECT id FROM t_operator WHERE id = ?1 OR identity = ?1",
            params![actor],
            |r| r.get(0),
        )
        .optional()?;
    let Some(operator) = operator else {
        return Ok(Err(format!(
            "an upgrade is an operator's act, and {actor} is no operator of the store"
        )));
    };
    let Some(steps) = steps_from(&from, releases) else {
        return Ok(Err(format!(
            "the store is at {from}, which {to} does not upgrade from"
        )));
    };
    // every version the store records loads with this release's loader, or
    // the upgrade, its dry run too, is refused naming each that does not,
    // since a store carried to a release that cannot load a version it
    // records answers 500 to every request touching that version (the
    // audit's durability U4)
    let versions: Vec<i64> = conn
        .prepare("SELECT version FROM of_declaration ORDER BY version")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let unloadable: Vec<String> = versions
        .iter()
        .filter_map(|v| crate::store::library_of(conn, *v).err().map(|e| e.0))
        .collect();
    if !unloadable.is_empty() {
        return Ok(Err(format!(
            "{to} does not read every flow version the store records, so the store stays at {from}, which does: {}",
            unloadable.join("; ")
        )));
    }
    if let Some(r) = steps.iter().find(|r| r.builtins_changed) {
        return Ok(Err(format!(
            "{} changes the built-ins, and re-recording the installed flows under them is not built (ADR-0177 decision 6)",
            r.name
        )));
    }
    let mut report = UpgradeReport {
        from: from.clone(),
        to,
        steps: steps
            .iter()
            .map(|r| (r.name.to_string(), r.changes.to_string()))
            .collect(),
        dry_run,
        upgraded: !dry_run && !steps.is_empty(),
        restored: None,
    };
    if dry_run {
        let tx = conn.transaction_with_behavior(Behavior::Immediate)?;
        for r in &steps {
            report.restored = step(&tx, r, now, &operator)?.or(report.restored);
        }
        tx.rollback()?;
    } else {
        for r in &steps {
            let tx = conn.transaction_with_behavior(Behavior::Immediate)?;
            report.restored = step(&tx, r, now, &operator)?.or(report.restored);
            tx.commit()?;
        }
    }
    Ok(Ok(report))
}

/// One release's step: its migration, its row, and the operator's act; and,
/// where the store is a copy and holds the restore table, the restore, before
/// the act takes a position (ADR-0207 decision 7). A copy at 0.1.0 is
/// restored at the step that adds the table, after the step before it
/// recorded its act, whose position the gap then starts past.
fn step(
    tx: &Transaction<'_>,
    r: &Release,
    now: i64,
    operator: &str,
) -> Result<Option<crate::store::Restore>, StoreError> {
    (r.migrate)(tx, now)?;
    let has_restores: i64 = tx.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'of_restore'",
        [],
        |row| row.get(0),
    )?;
    let restored = if has_restores > 0 {
        crate::store::restore_copy(tx, now)?
    } else {
        None
    };
    let at = timestamp_text(now);
    tx.execute(
        "INSERT INTO of_engine_release (seq, release, installed_at, installed_by) \
         VALUES ((SELECT COALESCE(max(seq), 0) + 1 FROM of_engine_release), ?1, ?2, ?3)",
        params![r.name, at, operator],
    )?;
    // the commit of the build that carried it, where the table holds the
    // column, which the step to 0.3.0 adds (the audit's durability U7)
    let has_commit: i64 = tx.query_row(
        "SELECT count(*) FROM pragma_table_info('of_engine_release') WHERE name = 'commit_id'",
        [],
        |row| row.get(0),
    )?;
    if has_commit > 0 {
        tx.execute(
            "UPDATE of_engine_release SET commit_id = ?1 WHERE seq = (SELECT max(seq) FROM of_engine_release)",
            params![crate::store::BUILD_COMMIT],
        )?;
    }
    // the operator's act, naming the release, as creating the store is
    // (ADR-0126): an event on the operator that changes nothing of it
    let position = next_counter(tx, "position")?;
    let txn = next_counter(tx, "txn")?;
    let (version, state): (i64, String) = tx.query_row(
        "SELECT version, state FROM t_operator WHERE id = ?1",
        params![operator],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let declared: i64 = tx.query_row("SELECT max(version) FROM of_declaration", [], |row| {
        row.get(0)
    })?;
    tx.execute(
        "INSERT INTO of_event (position, txn, object_id, object_seq, transition, from_state, to_state, changes_state, \
         source, actor_id, actor_kind, declaration_version, taint_version, recorded_at, occurred_at, payload, reads, \
         context) \
         VALUES (?1, ?2, ?3, ?4, 'upgrade', ?5, ?5, 0, 'observed', ?3, 'human', ?6, 0, ?7, ?7, '{}', '{}', ?8)",
        params![
            position,
            txn,
            operator,
            version + 1,
            state,
            declared,
            at,
            format!("upgrade:{}", r.name)
        ],
    )?;
    tx.execute(
        "UPDATE t_operator SET version = version + 1, last_event = ?2 WHERE id = ?1",
        params![operator, position],
    )?;
    Ok(restored)
}

/// The fingerprint this core's store has, which its release records.
pub fn fingerprint() -> String {
    release_fingerprint()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_release_is_this_cores_and_holds_its_store() {
        let last = RELEASES.last().unwrap();
        assert_eq!(last.name, RELEASE);
        assert_eq!(
            last.fingerprint,
            fingerprint(),
            "the store's own tables or the built-ins changed: that is a new release, with a migration from \
             this one, in RELEASES, recording this fingerprint (ADR-0177 decision 1)"
        );
    }

    /// A store on PostgreSQL is upgraded as a file's is: each release
    /// between a step of its own, its row and its operator's act recorded,
    /// a dry run leaving it as it was; and refused while a service holds the
    /// store (durability on PostgreSQL 6).
    #[test]
    fn a_store_on_postgresql_is_upgraded_through_each_release_between() {
        let base = std::env::var(crate::store::SANDBOX_POSTGRES).unwrap_or_default();
        if base.trim().is_empty() {
            eprintln!("skipped on SQLite: an upgrade of a store on PostgreSQL");
            return;
        }
        let schema = format!("upgraded_{}", std::process::id());
        let admin = Connection::postgres(&base).unwrap();
        admin
            .execute_batch(&format!(
                "DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}"
            ))
            .unwrap();
        let config =
            crate::db::PgConfig::parse(&format!("{base} options='-c search_path={schema}'"), None)
                .unwrap();
        // the store made at this release, its service gone
        drop(crate::store::Store::open_postgres(&config, 1_767_225_600, true).unwrap());
        let releases = [
            Release {
                name: crate::store::BUILTINS,
                from: &[],
                fingerprint: "",
                changes: "",
                builtins_changed: false,
                migrate: |_, _| Ok(()),
            },
            Release {
                name: "objectflow-core 0.3.9",
                from: &[crate::store::BUILTINS],
                fingerprint: "",
                changes: "a table, for the test",
                builtins_changed: false,
                migrate: |tx, _| {
                    tx.execute_batch("CREATE TABLE of_probe_upgrade (n INTEGER)")?;
                    Ok(())
                },
            },
        ];
        let at = || store_release_postgres(&config).unwrap();
        let dry = upgrade_postgres_through(&config, 0, crate::model::OPERATOR, true, &releases)
            .unwrap()
            .unwrap();
        assert_eq!((dry.steps.len(), dry.upgraded), (1, false));
        assert_eq!(
            at().as_deref(),
            Some(crate::store::BUILTINS),
            "a dry run kept nothing"
        );
        {
            let _service = crate::store::Store::open_postgres(&config, 0, false).unwrap();
            let refused =
                upgrade_postgres_through(&config, 0, crate::model::OPERATOR, false, &releases)
                    .unwrap()
                    .unwrap_err();
            assert!(
                refused.contains("another service holds the store"),
                "{refused}"
            );
        }
        let done = upgrade_postgres_through(&config, 0, crate::model::OPERATOR, false, &releases)
            .unwrap()
            .unwrap();
        assert!(done.upgraded);
        assert_eq!(at().as_deref(), Some("objectflow-core 0.3.9"));
        let conn = Connection::postgres_with(&config).unwrap();
        let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            count(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'of_probe_upgrade'"
            ),
            1,
            "the release's migration ran"
        );
        assert_eq!(
            count("SELECT count(*) FROM of_event WHERE transition = 'upgrade'"),
            1,
            "the operator's act recorded"
        );
        drop(conn);
        admin
            .execute_batch(&format!("DROP SCHEMA {schema} CASCADE"))
            .unwrap();
    }

    #[test]
    fn a_store_further_behind_passes_through_each_release_between() {
        let releases = [
            Release {
                name: "a",
                from: &[],
                fingerprint: "",
                changes: "",
                builtins_changed: false,
                migrate: |_, _| Ok(()),
            },
            Release {
                name: "b",
                from: &["a"],
                fingerprint: "",
                changes: "",
                builtins_changed: false,
                migrate: |_, _| Ok(()),
            },
            Release {
                name: "c",
                from: &["b"],
                fingerprint: "",
                changes: "",
                builtins_changed: false,
                migrate: |_, _| Ok(()),
            },
        ];
        let names =
            |s: Option<Vec<&Release>>| s.map(|v| v.iter().map(|r| r.name).collect::<Vec<_>>());
        assert_eq!(names(steps_from("a", &releases)), Some(vec!["b", "c"]));
        assert_eq!(names(steps_from("c", &releases)), Some(vec![]));
        // a release none upgrades from, a later one's among them
        assert_eq!(names(steps_from("d", &releases)), None);
        // a chain that turns back on itself, never reaching the last release,
        // ends, answering none
        let cycle = [
            Release {
                name: "x",
                from: &["y"],
                ..releases[0]
            },
            Release {
                name: "y",
                from: &["x"],
                ..releases[0]
            },
            Release {
                name: "z",
                from: &["w"],
                ..releases[0]
            },
        ];
        assert_eq!(names(steps_from("x", &cycle)), None);
    }
}

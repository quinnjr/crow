/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Binds the values of a sea-query statement as rusqlite parameters.
//!
//! This replaces the `sea-query-rusqlite` crate, whose latest release
//! (0.8.0) requires rusqlite 0.38. That rusqlite bundles a SQLite older than
//! 3.54, which is affected by RUSTSEC-2026-0459. The API is the same as the
//! crate's: `statement.build_rusqlite(SqliteQueryBuilder)` returns the SQL and
//! a [`RusqliteValues`], and [`RusqliteValues::as_params`] gives the
//! parameters to pass to rusqlite.
//!
//! The conversion follows `sea-query-rusqlite` 0.8.0 (MIT OR Apache-2.0).
//! Only the value types of sea-query's default build are handled. Enabling a
//! sea-query feature that adds a `Value` variant, such as `with-json`, makes
//! the match in [`RusqliteValue::to_sql`] fail to compile until the variant
//! is handled here.

use rusqlite::ToSql;
use rusqlite::types::{Null, ToSqlOutput};
use sea_query::{
    DeleteStatement, InsertStatement, OptionEnum, QueryBuilder, SelectStatement, UpdateStatement,
    Value, WithQuery,
};

/// One sea-query value, bound as a rusqlite parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct RusqliteValue(pub Value);

/// The values of a built statement, in parameter order.
#[derive(Clone, Debug, PartialEq)]
pub struct RusqliteValues(pub Vec<RusqliteValue>);

impl RusqliteValues {
    /// The values as the parameter slice rusqlite takes.
    pub fn as_params(&self) -> Vec<&dyn ToSql> {
        self.0.iter().map(|value| value as &dyn ToSql).collect()
    }
}

/// Builds a sea-query statement into SQL and its rusqlite parameters.
pub trait RusqliteBinder {
    fn build_rusqlite<T: QueryBuilder>(&self, query_builder: T) -> (String, RusqliteValues);
}

macro_rules! impl_rusqlite_binder {
    ($($statement:ty),+) => {
        $(
            impl RusqliteBinder for $statement {
                fn build_rusqlite<T: QueryBuilder>(
                    &self,
                    query_builder: T,
                ) -> (String, RusqliteValues) {
                    let (query, values) = self.build(query_builder);
                    (
                        query,
                        RusqliteValues(values.into_iter().map(RusqliteValue).collect()),
                    )
                }
            }
        )+
    };
}

impl_rusqlite_binder!(
    SelectStatement,
    UpdateStatement,
    InsertStatement,
    DeleteStatement,
    WithQuery
);

impl ToSql for RusqliteValue {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match &self.0 {
            Value::Bool(value) => value.to_sql(),
            Value::TinyInt(value) => value.to_sql(),
            Value::SmallInt(value) => value.to_sql(),
            Value::Int(value) => value.to_sql(),
            Value::BigInt(value) => value.to_sql(),
            Value::TinyUnsigned(value) => value.to_sql(),
            Value::SmallUnsigned(value) => value.to_sql(),
            Value::Unsigned(value) => value.to_sql(),
            // Fails, rather than wrapping, for a value above `i64::MAX`.
            Value::BigUnsigned(value) => value.to_sql(),
            Value::Float(value) => value.to_sql(),
            Value::Double(value) => value.to_sql(),
            Value::String(Some(value)) => value.as_str().to_sql(),
            Value::Enum(OptionEnum::Some(value)) => value.value.as_ref().to_sql(),
            Value::Char(Some(value)) => Ok(ToSqlOutput::from(value.to_string())),
            Value::Bytes(Some(value)) => value.as_slice().to_sql(),
            Value::String(None) |
            Value::Enum(OptionEnum::None(_)) |
            Value::Char(None) |
            Value::Bytes(None) => Null.to_sql(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use sea_query::{Expr, ExprTrait, Iden, Query, SqliteQueryBuilder};

    use super::RusqliteBinder;

    #[derive(Iden)]
    enum Items {
        Table,
        Id,
        Name,
        Data,
        Size,
    }

    #[test]
    fn binds_values_and_nulls() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("CREATE TABLE items (id INTEGER, name TEXT, data BLOB, size INTEGER)")
            .unwrap();

        for (id, name, data) in [(1_i64, Some("one"), Some(vec![1_u8, 2])), (2, None, None)] {
            let (sql, values) = Query::insert()
                .into_table(Items::Table)
                .columns([Items::Id, Items::Name, Items::Data, Items::Size])
                .values_panic([
                    id.into(),
                    name.map(str::to_owned).into(),
                    data.into(),
                    u64::try_from(id).unwrap().into(),
                ])
                .build_rusqlite(SqliteQueryBuilder);
            connection.execute(&sql, &*values.as_params()).unwrap();
        }

        let (sql, values) = Query::select()
            .columns([Items::Name, Items::Data, Items::Size])
            .from(Items::Table)
            .and_where(Expr::col(Items::Id).eq(2))
            .build_rusqlite(SqliteQueryBuilder);
        let row: (Option<String>, Option<Vec<u8>>, i64) = connection
            .query_row(&sql, &*values.as_params(), |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!(row, (None, None, 2));

        let (sql, values) = Query::select()
            .columns([Items::Name, Items::Data])
            .from(Items::Table)
            .and_where(Expr::col(Items::Id).eq(1))
            .build_rusqlite(SqliteQueryBuilder);
        let row: (String, Vec<u8>) = connection
            .query_row(&sql, &*values.as_params(), |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(row, ("one".to_owned(), vec![1, 2]));
    }

    #[test]
    fn big_unsigned_above_i64_max_is_an_error() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("CREATE TABLE items (size INTEGER)")
            .unwrap();
        let (sql, values) = Query::insert()
            .into_table(Items::Table)
            .columns([Items::Size])
            .values_panic([u64::MAX.into()])
            .build_rusqlite(SqliteQueryBuilder);
        assert!(connection.execute(&sql, &*values.as_params()).is_err());
    }
}

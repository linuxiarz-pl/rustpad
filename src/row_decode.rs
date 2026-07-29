/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use sqlx::{ColumnIndex, Error, Row, any::AnyRow};

pub fn text<I>(row: &AnyRow, index: I) -> Result<String, Error>
where
    I: ColumnIndex<AnyRow> + Copy,
{
    match row.try_get::<String, _>(index) {
        Ok(value) => Ok(value),
        Err(string_error) => match row.try_get::<Vec<u8>, _>(index) {
            Ok(value) => String::from_utf8(value).map_err(|error| Error::Decode(Box::new(error))),
            Err(_) => Err(string_error),
        },
    }
}

pub fn optional_text<I>(row: &AnyRow, index: I) -> Result<Option<String>, Error>
where
    I: ColumnIndex<AnyRow> + Copy,
{
    match row.try_get::<Option<String>, _>(index) {
        Ok(value) => Ok(value),
        Err(string_error) => match row.try_get::<Option<Vec<u8>>, _>(index) {
            Ok(Some(value)) => String::from_utf8(value)
                .map(Some)
                .map_err(|error| Error::Decode(Box::new(error))),
            Ok(None) => Ok(None),
            Err(_) => Err(string_error),
        },
    }
}

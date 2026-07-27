use sqlx::{any::AnyRow, ColumnIndex, Error, Row};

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

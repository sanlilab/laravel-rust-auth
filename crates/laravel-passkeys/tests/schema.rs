//! The names the migrations give indexes and foreign keys.

#[expect(dead_code, reason = "this test only migrates the database, so it uses no helpers")]
mod common;

use laravel::db::{self, AnyConnection};

/// PostgreSQL cuts longer names short, and MySQL refuses names over 64 characters.
const NAME_LIMIT: usize = 63;

#[laravel::test(app = common::create)]
async fn index_and_foreign_key_names_fit_postgres_and_mysql() -> laravel::Result<()> {
    let names = index_and_foreign_key_names().await?;

    let too_long: Vec<&String> = names.iter().filter(|name| name.len() > NAME_LIMIT).collect();
    assert!(too_long.is_empty(), "longer than {NAME_LIMIT} characters: {too_long:?}");

    Ok(())
}

async fn index_and_foreign_key_names() -> laravel::Result<Vec<String>> {
    let connection = db::default_connection()?;
    let mut names = Vec::new();
    let mut unnamed_foreign_keys = 0;

    for table in connection.schema().tables().await? {
        let indexes = connection.schema().indexes(&table.name).await?;
        names.extend(indexes.into_iter().map(|index| index.name));
        for foreign_key in connection.schema().foreign_keys(&table.name).await? {
            match foreign_key.name {
                Some(name) => names.push(name),
                None => unnamed_foreign_keys += 1,
            }
        }
    }

    if unnamed_foreign_keys > 0 {
        let from_sql = sqlite_foreign_key_names(&connection).await?;
        assert_eq!(
            from_sql.len(),
            unnamed_foreign_keys,
            "foreign key names read from SQL: {from_sql:?}"
        );
        names.extend(from_sql);
    }

    Ok(names)
}

/// SQLite doesn't report the names of foreign keys, but keeps them in each table's SQL.
async fn sqlite_foreign_key_names(connection: &AnyConnection) -> laravel::Result<Vec<String>> {
    let mut names = Vec::new();

    for table in connection
        .query("select sql from sqlite_master where type = 'table'")
        .select()
        .await?
    {
        let sql: String = table.try_get("sql")?;
        for constraint in sql.split("constraint `").skip(1) {
            if let Some((name, definition)) = constraint.split_once('`')
                && definition.starts_with(" foreign key")
            {
                names.push(name.to_owned());
            }
        }
    }

    Ok(names)
}

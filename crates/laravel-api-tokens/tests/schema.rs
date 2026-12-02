//! The names the migrations give indexes and foreign keys.

#[expect(dead_code, reason = "this test only migrates the database, so it uses no helpers")]
mod common;

use laravel::db::{self, Driver};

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

    for table in connection.schema().tables().await? {
        let indexes = connection.schema().indexes(&table.name).await?;
        names.extend(indexes.into_iter().map(|index| index.name));
        let foreign_keys = connection.schema().foreign_keys(&table.name).await?;
        names.extend(foreign_keys.into_iter().filter_map(|key| key.name));
    }

    // SQLite doesn't report the names of foreign keys, but keeps them in each table's SQL.
    if connection.driver() == Driver::Sqlite {
        let tables = connection
            .query("select sql from sqlite_master where type = 'table'")
            .select()
            .await?;
        for table in tables {
            let sql: String = table.try_get("sql")?;
            let constraints = sql.split("constraint `").skip(1);
            names.extend(constraints.filter_map(|rest| Some(rest.split_once('`')?.0.to_owned())));
        }
    }

    Ok(names)
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("image_galleries", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.string("image_path");
            table.string("image_alt").nullable();
            table.string("remarks").nullable();
            table.timestamps();
        })
        .await
}

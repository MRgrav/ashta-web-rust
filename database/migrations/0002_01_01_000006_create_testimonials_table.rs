use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("testimonials", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.string("profile_image").nullable();
            table.string("name");
            table.text("bio").nullable();
            table.text("message").nullable();
            table.small_integer("ratings").nullable();
            table.jsonb("extra").nullable();
            table.timestamps();
        })
        .await
}

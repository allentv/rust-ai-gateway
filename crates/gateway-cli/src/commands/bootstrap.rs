use anyhow::{Context, Result};
use gateway_core::auth::password::hash_password;
use gateway_core::storage::StorageFactory;
use gateway_core::user_store::UserStore;

/// Run the bootstrap command: create the initial admin user.
pub async fn run(email: String, config_path: &str) -> Result<()> {
    // Load config
    let config =
        gateway_config::validation::load_config_with_env(config_path).context("Failed to load configuration")?;

    // Create storage backend
    let backend = StorageFactory::create(&config.storage)
        .await
        .context("Failed to create storage backend")?;

    // Run migrations
    backend
        .run_migrations()
        .await
        .context("Failed to run database migrations")?;

    let pool = backend.pool().as_pool();

    // Check admin count — only allow bootstrap when 0 admins exist
    let admin_count = UserStore::admin_count(pool)
        .await
        .context("Failed to count admin users")?;

    if admin_count > 0 {
        anyhow::bail!(
            "Bootstrap failed: {} admin user(s) already exist. \
             Use the API to create additional users.",
            admin_count
        );
    }

    // Prompt for password
    let password = rpassword::prompt_password("Enter admin password: ").context("Failed to read password")?;

    if password.len() < 8 {
        anyhow::bail!("Password must be at least 8 characters");
    }

    let confirm =
        rpassword::prompt_password("Confirm admin password: ").context("Failed to read password confirmation")?;

    if password != confirm {
        anyhow::bail!("Passwords do not match");
    }

    // Get bcrypt cost from config (default 12)
    let bcrypt_cost = config
        .auth
        .password
        .as_ref()
        .map(|p| p.bcrypt_cost)
        .unwrap_or(12);

    // Hash password
    let hash = hash_password(&password, bcrypt_cost).map_err(|e| anyhow::anyhow!("Failed to hash password: {}", e))?;

    // Create admin user
    let user = UserStore::create_user(pool, &email, Some(&hash), "Admin", "admin", "password")
        .await
        .context("Failed to create admin user")?;

    println!("✓ Admin user created successfully");
    println!("  Email: {}", user.email);
    println!("  Role: {}", user.role);
    println!("  ID: {}", user.id);

    Ok(())
}

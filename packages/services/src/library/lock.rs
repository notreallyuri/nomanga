use crate::error::{ServiceError, ServiceResult};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core};
use argon2::Argon2;
use chrono::Utc;
use sqlx::SqlitePool;

pub async fn has_password(pool: &SqlitePool) -> ServiceResult<bool> {
    let row = sqlx::query_scalar!("SELECT password_hash FROM library_lock WHERE id = 1")
        .fetch_optional(pool)
        .await?;

    Ok(row.is_some())
}

async fn matches_hash(password: &str, hash: &str) -> bool {
    let password = password.to_owned();
    let hash = hash.to_owned();

    tokio::task::spawn_blocking(move || {
        let Ok(parsed) = PasswordHash::new(&hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

pub async fn verify_password(pool: &SqlitePool, password: &str) -> ServiceResult<bool> {
    let Some(stored) = sqlx::query_scalar!("SELECT password_hash FROM library_lock WHERE id = 1")
        .fetch_optional(pool)
        .await?
    else {
        return Ok(false);
    };

    Ok(matches_hash(password, &stored).await)
}

pub async fn set_password(
    pool: &SqlitePool,
    current: Option<&str>,
    new: &str,
) -> ServiceResult<()> {
    if new.trim().is_empty() {
        return Err(ServiceError::LibraryLockEmpty);
    }

    let stored: Option<String> =
        sqlx::query_scalar!("SELECT password_hash FROM library_lock WHERE id = 1")
            .fetch_optional(pool)
            .await?;

    if let Some(ref expected_hash) = stored {
        let ok = match current {
            Some(current) => matches_hash(current, expected_hash).await,
            None => false,
        };

        if !ok {
            return Err(ServiceError::LibraryLockPassword);
        }
    }

    let new = new.to_owned();
    let hash = tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut rand_core::OsRng);
        Argon2::default()
            .hash_password(new.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| ServiceError::LibraryLockHash(e.to_string()))
    })
    .await
    .map_err(|e| ServiceError::LibraryLockHash(e.to_string()))??;

    let now = Utc::now().to_rfc3339();

    let result = match stored {
        None => {
            sqlx::query(
                "INSERT INTO library_lock (id, password_hash, updated_at) VALUES (1, ?, ?)
                 ON CONFLICT (id) DO NOTHING",
            )
            .bind(&hash)
            .bind(&now)
            .execute(pool)
            .await?
        }
        Some(ref expected_hash) => {
            sqlx::query(
                "UPDATE library_lock SET password_hash = ?, updated_at = ?
                  WHERE id = 1 AND password_hash = ?",
            )
            .bind(&hash)
            .bind(&now)
            .bind(expected_hash)
            .execute(pool)
            .await?
        }
    };

    if result.rows_affected() == 0 {
        return Err(ServiceError::LibraryLockPassword);
    }

    Ok(())
}

pub async fn clear_password(pool: &SqlitePool) -> ServiceResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query!("DELETE FROM library_lock WHERE id = 1")
        .execute(&mut *tx)
        .await?;

    sqlx::query!("UPDATE category SET locked = 0 WHERE locked = 1")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::library::categories;

    #[tokio::test]
    async fn set_verify_and_reset() {
        let pool = open_in_memory().await.unwrap();

        assert!(!has_password(&pool).await.unwrap());
        assert!(!verify_password(&pool, "hunter2").await.unwrap());

        set_password(&pool, None, "hunter2").await.unwrap();
        assert!(has_password(&pool).await.unwrap());
        assert!(verify_password(&pool, "hunter2").await.unwrap());
        assert!(!verify_password(&pool, "wrong").await.unwrap());

        // Changing without the current password is refused.
        assert!(set_password(&pool, None, "next").await.is_err());
        assert!(set_password(&pool, Some("wrong"), "next").await.is_err());
        set_password(&pool, Some("hunter2"), "next").await.unwrap();
        assert!(verify_password(&pool, "next").await.unwrap());
    }

    #[tokio::test]
    async fn reset_unlocks_categories() {
        let pool = open_in_memory().await.unwrap();

        let category = categories::create_category(&pool, "Stash").await.unwrap();
        set_password(&pool, None, "hunter2").await.unwrap();

        categories::update_category_options(
            &pool,
            &category.id,
            &categories::CategoryOptions {
                hidden: false,
                locked: true,
                is_default: false,
                skip_updates: false,
                sort_mode: categories::CategorySort::Added,
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

        clear_password(&pool).await.unwrap();

        assert!(!has_password(&pool).await.unwrap());
        let listed = categories::list_categories(&pool).await.unwrap();
        assert!(listed.iter().all(|c| !c.locked));
    }

    #[tokio::test]
    async fn refuses_an_empty_password() {
        let pool = open_in_memory().await.unwrap();

        let err = set_password(&pool, None, "   ").await.unwrap_err();
        assert!(matches!(err, ServiceError::LibraryLockEmpty));
        assert!(!has_password(&pool).await.unwrap());

        set_password(&pool, None, "hunter2").await.unwrap();
        let err = set_password(&pool, Some("hunter2"), "").await.unwrap_err();
        assert!(matches!(err, ServiceError::LibraryLockEmpty));
        assert!(verify_password(&pool, "hunter2").await.unwrap());
    }
}

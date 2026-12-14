//! The configured CMU OAuth provider establishes membership. A validated OIDC session is sufficient; optional email metadata does not introduce a second verification step.

use axum::{
    Extension, Json,
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
};
use axum_oidc::{AdditionalClaims, OidcClaims, OidcUserInfo, openidconnect};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub struct OidcConfig {
    pub keycloak_url: String,
    pub keycloak_realm: String,
    pub client_id: String,
    pub client_secret: String,
    pub app_url: String,
    pub oauth_relay_url: String,
    pub project_admin_group: String,
}

/// Group path granting administrative capabilities
pub struct AuthConfig {
    pub project_admin_group: String,
}

/// Group memberships carried on the OIDC token as full paths
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupClaims {
    #[serde(default)]
    pub groups: Vec<String>,
}

impl openidconnect::AdditionalClaims for GroupClaims {}
impl AdditionalClaims for GroupClaims {}

/// Authenticated user extracted from OIDC claims
pub struct CurrentUser {
    pub subject: String,
    pub name: String,
    pub groups: Vec<String>,
    pub andrew_id: String,
}

impl CurrentUser {
    pub fn is_admin(&self, cfg: &AuthConfig) -> bool {
        self.groups.contains(&cfg.project_admin_group)
    }
}

impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let claims = OidcClaims::<GroupClaims>::from_request_parts(parts, state)
            .await
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        // OidcClaims is installed only after the middleware validates the configured issuer's session. UserInfo is optional metadata, never a membership gate.
        let user_info = parts
            .extensions
            .get::<OidcUserInfo<GroupClaims>>()
            .filter(|info| info.standard_claims.subject() == claims.subject());
        let email = claims.email().map(|email| email.as_str()).or_else(|| {
            user_info.and_then(|info| info.standard_claims.email().map(|email| email.as_str()))
        });
        let subject = claims.subject().to_string();
        let name = display_name(&claims);
        let groups = claims.additional_claims().groups.clone();

        let andrew_id = profile_identifier(
            &subject,
            email,
            claims
                .preferred_username()
                .map(|username| username.as_str()),
        );
        Ok(CurrentUser {
            andrew_id,
            subject,
            name,
            groups,
        })
    }
}

fn display_name(claims: &OidcClaims<GroupClaims>) -> String {
    claims
        .name()
        .and_then(|name| name.get(None))
        .map(|name| name.as_str().to_owned())
        .or_else(|| {
            claims
                .preferred_username()
                .map(|name| name.as_str().to_owned())
        })
        .unwrap_or_else(|| claims.subject().to_string())
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct SessionInfo {
    name: Option<String>,
    can_access_member_catalog: bool,
}

/// Identifies the signed-in account for the header. Member APIs still use CurrentUser.
#[utoipa::path(
    get,
    path = "/auth/status",
    tag = "auth",
    responses((status = OK, body = SessionInfo))
)]
pub async fn status(
    claims: Option<OidcClaims<GroupClaims>>,
    user: Result<CurrentUser, StatusCode>,
    backend: Option<Extension<crate::backend::Backend>>,
) -> Json<SessionInfo> {
    // Register verified sign-ins so people can be found before visiting Friends.
    // A directory write failure must not revoke an otherwise valid CMU session.
    if let (Ok(current), Some(Extension(backend))) = (&user, backend)
        && let Err(error) = crate::backend::register_user(&backend, current)
    {
        tracing::warn!(status = %error.0, "Could not update the signed-in profile directory");
    }
    Json(SessionInfo {
        name: claims.as_ref().map(display_name),
        can_access_member_catalog: user.is_ok(),
    })
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct UserInfo {
    pub subject: String,
    pub name: String,
    pub can_create: bool,
    pub is_admin: bool,
}

#[utoipa::path(
    get,
    path = "/api/me",
    tag = "auth",
    responses((status = OK, body = UserInfo), (status = UNAUTHORIZED))
)]
pub async fn me(
    user: Result<CurrentUser, StatusCode>,
    Extension(auth): Extension<Arc<AuthConfig>>,
    Extension(backend): Extension<crate::backend::Backend>,
) -> Result<Json<UserInfo>, crate::backend::ApiError> {
    let user = user.map_err(|status| {
        crate::backend::ApiError(status, "Sign in with CMU to access your account.".into())
    })?;
    crate::backend::register_user(&backend, &user)?;
    Ok(Json(UserInfo {
        can_create: true,
        is_admin: user.is_admin(&auth),
        name: user.name,
        subject: user.subject,
    }))
}

fn profile_identifier(subject: &str, email: Option<&str>, username: Option<&str>) -> String {
    email
        .and_then(|value| value.split_once('@').map(|(local, _)| local))
        .filter(|value| !value.trim().is_empty())
        .or(username.filter(|value| !value.trim().is_empty()))
        .unwrap_or(subject)
        .trim()
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn anonymous_session_status_is_a_successful_signed_out_response() {
        use axum::response::IntoResponse;

        let response = status(None, Err(StatusCode::UNAUTHORIZED), None)
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            &body[..],
            br#"{"name":null,"can_access_member_catalog":false}"#
        );
    }

    fn claims(metadata: serde_json::Value) -> OidcClaims<GroupClaims> {
        let mut value = serde_json::json!({
            "iss": "https://configured-cmu-issuer.example", "sub": "stable-subject",
            "aud": "courses", "exp": 4102444800_i64, "iat": 1700000000,
            "name": "Test Member", "groups": ["/courses/member"]
        });
        value
            .as_object_mut()
            .unwrap()
            .extend(metadata.as_object().unwrap().clone());
        OidcClaims(serde_json::from_value(value).unwrap())
    }

    #[tokio::test]
    async fn cmu_oauth_sessions_grant_membership_without_email_verification_or_user_info() {
        for metadata in [
            serde_json::json!({"email": "user@cmu.edu", "email_verified": false}),
            serde_json::json!({"email": "user@cmu.edu"}),
            serde_json::json!({"preferred_username": "user"}),
            serde_json::json!({}),
        ] {
            let claims = claims(metadata);
            let mut request = axum::http::Request::new(());
            request.extensions_mut().insert(claims.clone());
            let (mut parts, _) = request.into_parts();
            let user = CurrentUser::from_request_parts(&mut parts, &())
                .await
                .unwrap();
            assert_eq!(user.subject, "stable-subject");
            assert_eq!(user.name, "Test Member");
            assert!(
                status(Some(claims), Ok(user), None)
                    .await
                    .0
                    .can_access_member_catalog
            );
        }
    }

    #[tokio::test]
    async fn missing_oauth_session_is_unauthorized() {
        let (mut parts, _) = axum::http::Request::new(()).into_parts();
        assert!(matches!(
            CurrentUser::from_request_parts(&mut parts, &()).await,
            Err(StatusCode::UNAUTHORIZED)
        ));
    }

    #[test]
    fn profile_metadata_is_optional_and_does_not_replace_subject_ownership() {
        assert_eq!(
            profile_identifier("subject", Some("User@cmu.edu"), None),
            "user"
        );
        assert_eq!(
            profile_identifier("subject", None, Some("Andrew")),
            "andrew"
        );
        assert_eq!(profile_identifier("subject", None, None), "subject");
    }
}

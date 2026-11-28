use askama::Template;

#[derive(Template)]
#[template(path = "auth_form.html")]
pub struct AuthForm {
    pub form_action: &'static str,
    pub next_path: String,
    pub submit_label: &'static str,
    pub autocomplete: &'static str,
    pub confirm_label: Option<&'static str>,
    pub error: Option<String>,
    pub alternate_link: Option<AlternateLink>,
}

pub struct AlternateLink {
    pub href: &'static str,
    pub label: &'static str,
}

pub const LOGIN_ACTION: &str = "/auth/login";
pub const REGISTER_ACTION: &str = "/auth/register";
pub const SETUP_ACTION: &str = "/auth/setup";

impl AuthForm {
    pub fn login(next_path: String, error: Option<String>) -> Self {
        AuthForm::login_inner(next_path, error, None)
    }

    pub fn login_offering_register(next_path: String, error: Option<String>) -> Self {
        AuthForm::login_inner(
            next_path,
            error,
            Some(AlternateLink {
                href: "/auth/register",
                label: "Create an account",
            }),
        )
    }

    fn login_inner(
        next_path: String,
        error: Option<String>,
        alternate_link: Option<AlternateLink>,
    ) -> Self {
        AuthForm {
            form_action: LOGIN_ACTION,
            next_path,
            submit_label: "Sign in",
            autocomplete: "current-password",
            confirm_label: None,
            error,
            alternate_link,
        }
    }

    pub fn setup(next_path: String, error: Option<String>) -> Self {
        AuthForm {
            form_action: SETUP_ACTION,
            next_path,
            submit_label: "Create the owner account",
            autocomplete: "new-password",
            confirm_label: Some("Confirm password"),
            error,
            alternate_link: None,
        }
    }

    pub fn register(next_path: String, error: Option<String>) -> Self {
        AuthForm {
            form_action: REGISTER_ACTION,
            next_path,
            submit_label: "Create account",
            autocomplete: "new-password",
            confirm_label: Some("Confirm password"),
            error,
            alternate_link: Some(AlternateLink {
                href: "/auth/login",
                label: "Sign in instead",
            }),
        }
    }
}

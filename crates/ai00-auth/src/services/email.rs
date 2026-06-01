use lettre::message::{header::ContentType, Mailbox, Message};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use std::collections::HashMap;

use crate::config::SmtpConfig;
use crate::models::CodePurpose;

#[derive(Clone)]
pub struct EmailService {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl EmailService {
    pub fn new(config: &SmtpConfig) -> anyhow::Result<Self> {
        let creds = Credentials::new(config.username.clone(), config.password.clone());
        let mailer = if config.tls {
            if config.port == 465 {
                AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?
                    .credentials(creds)
                    .build()
            } else {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?
                    .port(config.port)
                    .credentials(creds)
                    .build()
            }
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
                .port(config.port)
                .credentials(creds)
                .build()
        };

        let from: Mailbox = config.from.parse()?;
        Ok(Self { mailer, from })
    }

    pub async fn send(
        &self,
        email: &str,
        subject: &str,
        body: &str,
    ) -> anyhow::Result<()> {
        let email_msg = Message::builder()
            .from(self.from.clone())
            .to(email.parse()?)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body.to_string())?;

        self.mailer.send(email_msg).await?;
        Ok(())
    }

    pub async fn send_templated(
        &self,
        email: &str,
        template_subject: &str,
        template_body: &str,
        variables: &HashMap<String, String>,
    ) -> anyhow::Result<()> {
        let subject = render_template(template_subject, variables);
        let body = render_template(template_body, variables);
        self.send(email, &subject, &body).await
    }

    pub async fn send_verification_code(
        &self,
        email: &str,
        code: &str,
        purpose: &CodePurpose,
    ) -> anyhow::Result<()> {
        let subject = match purpose {
            CodePurpose::Register => "Your verification code for registration",
            CodePurpose::ResetPassword => "Your password reset verification code",
            CodePurpose::BindEmail => "Your email binding verification code",
        };

        let body = format!(
            "Your verification code is: {}\n\nThis code will expire in 5 minutes. Do not share it with anyone.",
            code
        );

        self.send(email, subject, &body).await
    }
}

fn render_template(template: &str, variables: &HashMap<String, String>) -> String {
    let mut result = template.to_string();
    for (key, value) in variables {
        result = result.replace(&format!("{{{{{}}}}}", key), value);
    }
    result
}

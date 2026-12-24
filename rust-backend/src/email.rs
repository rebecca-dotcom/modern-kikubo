// email.rs — emails sent to buyers and sellers through Gmail.

use lettre::{
    message::header::ContentType,
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};

use crate::config::Settings;

// To the buyer when an order is placed.
pub async fn send_order_confirmation(
    settings: &Settings,
    to_email: &str,
    to_name: &str,
    order_id: &str,
    amount: i32,
    items: &[String],
    delivery_address: &str,
) {
    if settings.smtp_user.is_empty() || settings.smtp_pass.is_empty() {
        return;
    }

    let items_html = items
        .iter()
        .map(|i| format!("<li>{}</li>", i))
        .collect::<Vec<_>>()
        .join("");

    let body = format!(
        r#"<div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;padding:24px">
  <h2 style="color:#2F7D5B">Order Confirmed ✓</h2>
  <p>Hi {to_name}, your order has been placed on <strong>Modern Kikubo</strong>.</p>
  <table style="width:100%;border-collapse:collapse;margin:16px 0">
    <tr><td style="padding:8px 0;color:#666">Order ID</td><td style="padding:8px 0;font-weight:600">#{short_id}</td></tr>
    <tr><td style="padding:8px 0;color:#666">Items</td><td style="padding:8px 0"><ul style="margin:0;padding-left:16px">{items_html}</ul></td></tr>
    <tr><td style="padding:8px 0;color:#666">Total</td><td style="padding:8px 0;font-weight:600;color:#2F7D5B">UGX {amount}</td></tr>
    <tr><td style="padding:8px 0;color:#666">Delivery to</td><td style="padding:8px 0">{delivery_address}</td></tr>
  </table>
  <p style="color:#555">Our boda rider will pick up and deliver your items soon. You will be notified when it's on the way.</p>
  <p style="color:#888;font-size:12px;margin-top:32px">Modern Kikubo — Uganda's second-hand marketplace</p>
</div>"#,
        to_name = to_name,
        short_id = &order_id[order_id.len().saturating_sub(6)..].to_uppercase(),
        items_html = items_html,
        amount = amount.to_formatted_string(),
        delivery_address = delivery_address,
    );

    let email = match Message::builder()
        .from(format!("Modern Kikubo <{}>", settings.smtp_user).parse().unwrap())
        .to(format!("{} <{}>", to_name, to_email).parse().unwrap())
        .subject("Your Modern Kikubo order is confirmed")
        .header(ContentType::TEXT_HTML)
        .body(body)
    {
        Ok(m) => m,
        Err(_) => return,
    };

    let creds = Credentials::new(settings.smtp_user.clone(), settings.smtp_pass.clone());

    let mailer = match AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("smtp.gmail.com") {
        Ok(b) => b.credentials(creds).build(),
        Err(_) => return,
    };

    let _ = mailer.send(email).await;
}

// To the buyer when payment succeeds.
pub async fn send_payment_confirmed(
    settings: &Settings,
    to_email: &str,
    to_name: &str,
    order_id: &str,
    amount: i32,
) {
    if settings.smtp_user.is_empty() || settings.smtp_pass.is_empty() {
        return;
    }

    let body = format!(
        r#"<div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;padding:24px">
  <h2 style="color:#2F7D5B">Payment Received ✓</h2>
  <p>Hi {to_name}, your payment of <strong>UGX {amount}</strong> for order <strong>#{short_id}</strong> has been confirmed.</p>
  <p style="color:#555">Your boda rider has been notified and will deliver your items shortly.</p>
  <p style="color:#888;font-size:12px;margin-top:32px">Modern Kikubo — Uganda's second-hand marketplace</p>
</div>"#,
        to_name = to_name,
        amount = amount.to_formatted_string(),
        short_id = &order_id[order_id.len().saturating_sub(6)..].to_uppercase(),
    );

    let email = match Message::builder()
        .from(format!("Modern Kikubo <{}>", settings.smtp_user).parse().unwrap())
        .to(format!("{} <{}>", to_name, to_email).parse().unwrap())
        .subject("Payment confirmed — Modern Kikubo")
        .header(ContentType::TEXT_HTML)
        .body(body)
    {
        Ok(m) => m,
        Err(_) => return,
    };

    let creds = Credentials::new(settings.smtp_user.clone(), settings.smtp_pass.clone());

    let mailer = match AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("smtp.gmail.com") {
        Ok(b) => b.credentials(creds).build(),
        Err(_) => return,
    };

    let _ = mailer.send(email).await;
}

// To the seller about a new order.
pub async fn send_vendor_new_order(
    settings: &Settings,
    vendor_email: &str,
    vendor_name: &str,
    order_id: &str,
    buyer_name: &str,
    amount: i32,
    items: &[String],
    delivery_address: &str,
) {
    if settings.smtp_user.is_empty() || settings.smtp_pass.is_empty() {
        return;
    }

    let items_html = items
        .iter()
        .map(|i| format!("<li>{}</li>", i))
        .collect::<Vec<_>>()
        .join("");

    let body = format!(
        r#"<div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;padding:24px">
  <h2 style="color:#2F7D5B">New Order Received!</h2>
  <p>Hi {vendor_name}, you have a new order on <strong>Modern Kikubo</strong>.</p>
  <table style="width:100%;border-collapse:collapse;margin:16px 0">
    <tr><td style="padding:8px 0;color:#666">Order ID</td><td style="padding:8px 0;font-weight:600">#{short_id}</td></tr>
    <tr><td style="padding:8px 0;color:#666">Buyer</td><td style="padding:8px 0">{buyer_name}</td></tr>
    <tr><td style="padding:8px 0;color:#666">Items</td><td style="padding:8px 0"><ul style="margin:0;padding-left:16px">{items_html}</ul></td></tr>
    <tr><td style="padding:8px 0;color:#666">Total</td><td style="padding:8px 0;font-weight:600;color:#2F7D5B">UGX {amount}</td></tr>
    <tr><td style="padding:8px 0;color:#666">Deliver to</td><td style="padding:8px 0">{delivery_address}</td></tr>
  </table>
  <p style="color:#555">Please prepare the item(s) for pickup. Payment will be confirmed once the buyer completes checkout.</p>
  <p style="color:#888;font-size:12px;margin-top:32px">Modern Kikubo — Uganda's second-hand marketplace</p>
</div>"#,
        vendor_name = vendor_name,
        short_id = &order_id[order_id.len().saturating_sub(6)..].to_uppercase(),
        buyer_name = buyer_name,
        items_html = items_html,
        amount = amount.to_formatted_string(),
        delivery_address = delivery_address,
    );

    let email = match Message::builder()
        .from(format!("Modern Kikubo <{}>", settings.smtp_user).parse().unwrap())
        .to(format!("{} <{}>", vendor_name, vendor_email).parse().unwrap())
        .subject("New order on Modern Kikubo!")
        .header(ContentType::TEXT_HTML)
        .body(body)
    {
        Ok(m) => m,
        Err(_) => return,
    };

    let creds = Credentials::new(settings.smtp_user.clone(), settings.smtp_pass.clone());

    let mailer = match AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("smtp.gmail.com") {
        Ok(b) => b.credentials(creds).build(),
        Err(_) => return,
    };

    let _ = mailer.send(email).await;
}

// To a seller whose subscription needs renewing.
pub async fn send_subscription_reminder(
    settings: &Settings,
    to_email: &str,
    to_name:  &str,
    shop_name: &str,
    days_left: i64,
    plan:      &str,
) {
    if settings.smtp_user.is_empty() || settings.smtp_pass.is_empty() {
        return;
    }

    let urgency = if days_left <= 1 { "⚠️ expires tomorrow" } else { &format!("expires in {} days", days_left) };
    let plan_label = match plan {
        "MONTHLY"   => "Monthly",
        "QUARTERLY" => "Quarterly",
        "YEARLY"    => "Yearly",
        _           => plan,
    };

    let body = format!(
        r#"<div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;padding:24px">
  <h2 style="color:#C8A255">Subscription Reminder</h2>
  <p>Hi {to_name}, your <strong>{plan_label}</strong> subscription for <strong>{shop_name}</strong> {urgency}.</p>
  <p style="color:#555">Renew now to keep your shop visible to buyers and avoid interruption to your listings.</p>
  <div style="margin:24px 0">
    <a href="https://modern-kikubo.vercel.app/vendor?tab=subscription"
       style="background:#2F7D5B;color:#fff;padding:12px 24px;border-radius:8px;text-decoration:none;font-weight:700;display:inline-block">
      Renew Subscription →
    </a>
  </div>
  <p style="color:#888;font-size:12px;margin-top:32px">Modern Kikubo — Uganda's second-hand marketplace</p>
</div>"#,
        to_name    = to_name,
        plan_label = plan_label,
        shop_name  = shop_name,
        urgency    = urgency,
    );

    let email = match Message::builder()
        .from(format!("Modern Kikubo <{}>", settings.smtp_user).parse().unwrap())
        .to(format!("{} <{}>", to_name, to_email).parse().unwrap())
        .subject(format!("Your shop subscription {} — Modern Kikubo", urgency))
        .header(ContentType::TEXT_HTML)
        .body(body)
    {
        Ok(m) => m,
        Err(_) => return,
    };

    let creds = Credentials::new(settings.smtp_user.clone(), settings.smtp_pass.clone());
    let mailer = match AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("smtp.gmail.com") {
        Ok(b) => b.credentials(creds).build(),
        Err(_) => return,
    };
    let _ = mailer.send(email).await;
}

trait FormatNumber {
    fn to_formatted_string(&self) -> String;
}

impl FormatNumber for i32 {
    fn to_formatted_string(&self) -> String {
        let s = self.to_string();
        let mut result = String::new();
        for (i, c) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 { result.push(','); }
            result.push(c);
        }
        result.chars().rev().collect()
    }
}

use std::sync::OnceLock;

use minijinja::{context, Environment, Value};

use super::minifier;
use crate::config::Settings;
use crate::error::Result;
use crate::theme;
use crate::utils::escape_html;

const TEMPLATE_NAME: &str = "document.html";
const TEMPLATE: &str = include_str!("../../templates/document.html");

#[derive(Debug)]
pub struct PageLink {
    pub id: String,
    pub title: String,
}

#[derive(Debug)]
pub struct PageView {
    /// Page id (`/guide/install`); empty for a single document.
    pub id: String,
    pub title: String,
    pub html: String,
    /// Table of contents markup; empty if the page has none.
    pub toc: String,
    pub prev: Option<PageLink>,
    pub next: Option<PageLink>,
}

/// Everything the template needs, apart from the theme.
#[derive(Debug)]
pub struct SiteView {
    pub is_site: bool,
    pub site_title: String,
    pub description: Option<String>,
    pub pages: Vec<PageView>,
    pub sidebar: String,
    pub search_json: Option<String>,
}

/// Page ids go into `id` and `href` attributes. Escape them ourselves so the
/// template engine does not also entity-encode their slashes.
fn attr(id: &str) -> Value {
    Value::from_safe_string(escape_html(id))
}

fn link_value(link: Option<PageLink>) -> Value {
    match link {
        Some(link) => context! { id => attr(&link.id), title => link.title },
        None => Value::from(()),
    }
}

fn page_value(page: PageView) -> Value {
    context! {
        id => attr(&page.id),
        title => page.title,
        html => page.html,
        toc => page.toc,
        prev => link_value(page.prev),
        next => link_value(page.next),
    }
}

fn environment() -> &'static Environment<'static> {
    static ENV: OnceLock<Environment<'static>> = OnceLock::new();
    ENV.get_or_init(|| {
        let mut env = Environment::new();
        env.add_template(TEMPLATE_NAME, TEMPLATE).expect("the built-in template is valid");
        env
    })
}

/// Combine pages, navigation, theme and scripts into one self-contained HTML document.
pub fn assemble(view: SiteView, settings: &Settings) -> Result<String> {
    let theme = theme::loader::load(&settings.theme)?;
    let mut css = theme.css;
    if let Some(accent) = &settings.accent {
        css.push_str(&format!("\n:root{{--accent:{accent}}}\n"));
    }
    let mut js = theme.js;
    if settings.minify {
        css = minifier::minify_css(&css);
        js = minifier::minify_js(&js);
    }
    // The assets sit inside <style> and <script>; make sure they cannot close them.
    let css = css.replace("</style", "<\\/style");
    let js = js.replace("</script", "<\\/script");

    let html = environment().get_template(TEMPLATE_NAME)?.render(context! {
        lang => settings.lang.clone(),
        theme => theme.name,
        mode => if view.is_site { "site" } else { "single" },
        is_site => view.is_site,
        site_title => view.site_title,
        description => view.description,
        pages => view.pages.into_iter().map(page_value).collect::<Vec<Value>>(),
        sidebar => view.sidebar,
        search_json => view.search_json,
        footer => settings.footer.clone(),
        css => css,
        js => js,
        version => env!("CARGO_PKG_VERSION"),
    })?;
    Ok(html)
}

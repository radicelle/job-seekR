mod common;
mod freework;
mod french_apis;
mod html_cards;
mod linkedin;
mod remote_apis;
mod schema_org;

pub use freework::extract_freework_json_offers;
pub use french_apis::{extract_adzuna_json_offers, extract_france_travail_v2_json_offers};
pub use linkedin::extract_linkedin_guest_cards;
pub use remote_apis::{
    extract_arbeitnow_json_offers, extract_jobicy_json_offers, extract_remoteok_json_offers,
    extract_remotive_json_offers,
};
pub use schema_org::extract_jobs_from_html;

pub(crate) use common::{extract_skills, parse_date_loose, resolve_url, strip_html_tags};

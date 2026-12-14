use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

use crate::errors::DomainError;

/// French pure-player job platforms supported by job-seekR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    #[serde(rename = "linkedin")]
    LinkedIn,
    WelcomeToTheJungle,
    HelloWork,
    Apec,
    FreeWork,
    FranceTravail,
    Cadremploi,
    Meteojob,
    Remotive,
    Arbeitnow,
    Jobicy,
    Adzuna,
    RemoteOk,
}

/// Rich metadata for a French pure-player job platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlatformInfo {
    pub id: Platform,
    pub slug: String,
    pub display_name: String,
    pub base_url: String,
    pub focus_area: String,
}

impl Platform {
    /// Returns all supported French pure-player platforms in canonical order.
    pub const fn all() -> &'static [Self] {
        &[
            Self::LinkedIn,
            Self::WelcomeToTheJungle,
            Self::HelloWork,
            Self::Apec,
            Self::FreeWork,
            Self::FranceTravail,
            Self::Cadremploi,
            Self::Meteojob,
            Self::Remotive,
            Self::Arbeitnow,
            Self::Jobicy,
            Self::Adzuna,
            Self::RemoteOk,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::LinkedIn => "linkedin",
            Self::WelcomeToTheJungle => "welcome_to_the_jungle",
            Self::HelloWork => "hello_work",
            Self::Apec => "apec",
            Self::FreeWork => "free_work",
            Self::FranceTravail => "france_travail",
            Self::Cadremploi => "cadremploi",
            Self::Meteojob => "meteojob",
            Self::Remotive => "remotive",
            Self::Arbeitnow => "arbeitnow",
            Self::Jobicy => "jobicy",
            Self::Adzuna => "adzuna",
            Self::RemoteOk => "remote_ok",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::LinkedIn => "LinkedIn",
            Self::WelcomeToTheJungle => "Welcome to the Jungle",
            Self::HelloWork => "HelloWork",
            Self::Apec => "APEC",
            Self::FreeWork => "Free-Work",
            Self::FranceTravail => "France Travail",
            Self::Cadremploi => "Cadremploi",
            Self::Meteojob => "Meteojob",
            Self::Remotive => "Remotive",
            Self::Arbeitnow => "Arbeitnow",
            Self::Jobicy => "Jobicy",
            Self::Adzuna => "Adzuna",
            Self::RemoteOk => "RemoteOK",
        }
    }

    pub const fn base_url(self) -> &'static str {
        match self {
            Self::LinkedIn => "https://www.linkedin.com",
            Self::WelcomeToTheJungle => "https://www.welcometothejungle.com",
            Self::HelloWork => "https://www.hellowork.com",
            Self::Apec => "https://www.apec.fr",
            Self::FreeWork => "https://www.free-work.com",
            Self::FranceTravail => "https://candidat.francetravail.fr",
            Self::Cadremploi => "https://www.cadremploi.fr",
            Self::Meteojob => "https://www.meteojob.com",
            Self::Remotive => "https://remotive.com",
            Self::Arbeitnow => "https://www.arbeitnow.com",
            Self::Jobicy => "https://jobicy.com",
            Self::Adzuna => "https://www.adzuna.fr",
            Self::RemoteOk => "https://remoteok.com",
        }
    }

    pub const fn focus_area(self) -> &'static str {
        match self {
            Self::LinkedIn => "Global & French professional network job board",
            Self::WelcomeToTheJungle => "Tech, startups & culture-first companies",
            Self::HelloWork => "Generalist French regional & national market",
            Self::Apec => "Executive & cadre roles across France",
            Self::FreeWork => "IT freelance, consulting & tech CDI",
            Self::FranceTravail => "National public employment aggregator",
            Self::Cadremploi => "Senior management & specialized cadres",
            Self::Meteojob => "AI-matched French cross-sector roles",
            Self::Remotive => "Remote tech & software jobs worldwide",
            Self::Arbeitnow => "European & remote tech job board",
            Self::Jobicy => "Remote-first jobs open to France & Europe",
            Self::Adzuna => "French job aggregator (official API)",
            Self::RemoteOk => "Global remote software & tech jobs",
        }
    }

    pub fn info(self) -> PlatformInfo {
        PlatformInfo {
            id: self,
            slug: self.slug().to_string(),
            display_name: self.display_name().to_string(),
            base_url: self.base_url().to_string(),
            focus_area: self.focus_area().to_string(),
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for Platform {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "linkedin" | "li" => Ok(Self::LinkedIn),
            "welcome_to_the_jungle" | "wttj" => Ok(Self::WelcomeToTheJungle),
            "hello_work" | "hellowork" => Ok(Self::HelloWork),
            "apec" => Ok(Self::Apec),
            "free_work" | "freework" => Ok(Self::FreeWork),
            "france_travail" | "francetravail" | "pole_emploi" => Ok(Self::FranceTravail),
            "cadremploi" => Ok(Self::Cadremploi),
            "meteojob" => Ok(Self::Meteojob),
            "remotive" => Ok(Self::Remotive),
            "arbeitnow" => Ok(Self::Arbeitnow),
            "jobicy" => Ok(Self::Jobicy),
            "adzuna" => Ok(Self::Adzuna),
            "remote_ok" | "remoteok" => Ok(Self::RemoteOk),
            other => Err(DomainError::UnknownPlatform {
                slug: other.to_string(),
            }),
        }
    }
}

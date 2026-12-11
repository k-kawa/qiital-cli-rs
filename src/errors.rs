use thiserror::Error;

pub const RED_BOLD: &str = "\x1b[31;1m";
pub const RED: &str = "\x1b[31m";
pub const BOLD: &str = "\x1b[1m";
pub const RESET: &str = "\x1b[0m";

#[derive(Debug, Error)]
pub enum QiitaError {
    #[error("{0}")]
    Fetch(String),

    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    BetaFeatureRequired(String),

    #[error("{0}")]
    ForbiddenOrBadRequest(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    UnprocessableEntity(String),

    #[error("{0}")]
    RateLimit(String),

    #[error("{0}")]
    InternalServer(String),

    #[error("{0}")]
    Unknown(String),

    #[error("profile is not exists '{0}'")]
    CredentialProfileNotFound(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("{0}")]
    Other(String),
}

pub fn handle_error(error: &QiitaError) {
    eprintln!("{error:?}");
    match error {
        QiitaError::Fetch(_) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストでネットワークエラーが発生しました{RESET}");
            eprintln!("{RED}  インターネットに接続されているかご確認ください{RESET}");
        }
        QiitaError::BadRequest(_) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストに失敗しました{RESET}");
            eprintln!("{RED}  記事、スライドファイルに不備がないかご確認ください{RESET}");
        }
        QiitaError::Unauthorized(_) => {
            eprintln!("{RED_BOLD}Qiitaの認証に失敗しました{RESET}");
            eprintln!("{RED}  loginコマンドでQiitaにログインしているかご確認ください{RESET}");
            eprintln!("{RED}  Qiitaのアクセストークンが正しいかご確認ください{RESET}");
        }
        QiitaError::Forbidden(_) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストに失敗しました{RESET}");
            eprintln!("{RED}  Qiitaのアクセストークンが正しいかご確認ください{RESET}");
            eprintln!("{RED}{RESET}");
        }
        QiitaError::BetaFeatureRequired(_) => {
            eprintln!(
                "{RED_BOLD}スライド機能はQiitaのベータ版を利用しているユーザーのみ利用できます{RESET}"
            );
        }
        QiitaError::ForbiddenOrBadRequest(_) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストに失敗しました{RESET}");
            eprintln!("{RED}  記事、スライドファイルに不備がないかご確認ください{RESET}");
            eprintln!("{RED}  または、Qiitaのアクセストークンが正しいかご確認ください{RESET}");
            eprintln!("{RED}{RESET}");
        }
        QiitaError::NotFound(_) => {
            eprintln!("{RED_BOLD}記事、スライドが見つかりませんでした{RESET}");
            eprintln!("{RED}  Qiita上で記事、スライドが削除されていないかご確認ください{RESET}");
        }
        QiitaError::UnprocessableEntity(msg) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストに失敗しました{RESET}");
            eprintln!("{RED}  {msg}{RESET}");
        }
        QiitaError::RateLimit(_) => {
            eprintln!("{RED_BOLD}Qiita APIのレートリミットに達しました{RESET}");
            eprintln!("{RED}  しばらく時間を置いてから再度お試しください{RESET}");
        }
        QiitaError::InternalServer(_) => {
            eprintln!("{RED_BOLD}Qiitaのサーバーでエラーが発生しました{RESET}");
            eprintln!("{RED}  しばらく時間を置いてから再度お試しください{RESET}");
        }
        QiitaError::Unknown(_) => {
            eprintln!("{RED_BOLD}Qiita APIへのリクエストで不明なエラーが発生しました{RESET}");
            eprintln!(
                "{RED}  バグの可能性がある場合は、Qiita Discussionsよりご報告いただけると幸いです{RESET}"
            );
            eprintln!("{RED}  https://github.com/increments/qiita-discussions{RESET}");
        }
        QiitaError::CredentialProfileNotFound(profile) => {
            eprintln!("CredentialError:\n  profile is not exists '{profile}'");
        }
        other => {
            eprintln!("{RED_BOLD}エラーが発生しました ({other}){RESET}");
            eprintln!(
                "{RED}  バグの可能性がある場合は、Qiita Discussionsよりご報告いただけると幸いです{RESET}"
            );
            eprintln!("{RED}  https://github.com/increments/qiita-discussions{RESET}");
        }
    }
}

use std::fs;
use std::path::{Component, Path, PathBuf};

use chrono::DateTime;
use serde_yaml::{Mapping, Value};
use walkdir::WalkDir;

use crate::api::{ApiItem, ApiTag, PostItemRequest};
use crate::errors::QiitaError;
use crate::frontmatter::{get_key, insert_key, parse_matter, stringify_matter};

/// Returns true if `rel_path` ends with `.md` and its first path component is not `.remote`.
pub fn is_local_markdown_filename(rel_path: &Path) -> bool {
    let is_md = rel_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e == "md")
        .unwrap_or(false);
    if !is_md {
        return false;
    }
    match rel_path.components().next() {
        Some(Component::Normal(first)) => first != ".remote",
        _ => false,
    }
}

/// Returns true when the markdown frontmatter contains `marp: true`.
pub fn is_slide_markdown(file_content: &str) -> bool {
    let parsed = parse_matter(file_content);
    matches!(get_key(&parsed.data, "marp"), Some(Value::Bool(true)))
}

#[derive(Debug, Clone)]
pub struct ArticleFileContent {
    pub raw_frontmatter: Mapping,
    pub title: String,
    pub tags: Vec<String>,
    pub secret: bool,
    pub updated_at: String,
    pub id: Option<String>,
    pub organization_url_name: Option<String>,
    pub slide: bool,
    pub ignore_publish: bool,
    pub posting_campaign_uuid: Option<String>,
    pub has_posting_campaign_uuid: bool,
    pub agreed_posting_campaign_term: Option<bool>,
    pub raw_body: String,
}

impl ArticleFileContent {
    pub fn parse(content: &str) -> Self {
        let parsed = parse_matter(content);
        let data = &parsed.data;

        let title = match get_key(data, "title") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let tags = match get_key(data, "tags") {
            Some(Value::Sequence(seq)) => seq
                .iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        let secret = matches!(get_key(data, "private"), Some(Value::Bool(true)));
        let updated_at = match get_key(data, "updated_at") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let id = match get_key(data, "id") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let organization_url_name = match get_key(data, "organization_url_name") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let slide = matches!(get_key(data, "slide"), Some(Value::Bool(true)));
        let ignore_publish = matches!(get_key(data, "ignorePublish"), Some(Value::Bool(true)));
        let has_posting_campaign_uuid = get_key(data, "posting_campaign_uuid").is_some();
        let posting_campaign_uuid = match get_key(data, "posting_campaign_uuid") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let agreed_posting_campaign_term = match get_key(data, "agreed_posting_campaign_term") {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        };

        Self {
            raw_frontmatter: parsed.data,
            title,
            tags,
            secret,
            updated_at,
            id,
            organization_url_name,
            slide,
            ignore_publish,
            posting_campaign_uuid,
            has_posting_campaign_uuid,
            agreed_posting_campaign_term,
            raw_body: parsed.content,
        }
    }

    pub fn empty(title: &str) -> Self {
        let mut fc = Self {
            raw_frontmatter: Mapping::new(),
            title: title.to_string(),
            tags: vec![String::new()],
            secret: false,
            updated_at: String::new(),
            id: None,
            organization_url_name: None,
            slide: false,
            ignore_publish: false,
            posting_campaign_uuid: None,
            has_posting_campaign_uuid: true,
            agreed_posting_campaign_term: Some(false),
            raw_body: "# new article body".to_string(),
        };
        fc.raw_frontmatter = fc.to_mapping();
        fc
    }

    pub fn from_api_item(item: &ApiItem) -> Self {
        let mut fc = Self {
            raw_frontmatter: Mapping::new(),
            title: item.title.clone(),
            tags: item.tags.iter().map(|t| t.name.clone()).collect(),
            secret: item.private,
            updated_at: item.updated_at.clone(),
            id: Some(item.id.clone()),
            organization_url_name: item.organization_url_name.clone(),
            slide: item.slide,
            ignore_publish: false,
            posting_campaign_uuid: item.posting_campaign_uuid.clone(),
            has_posting_campaign_uuid: item.posting_campaign_uuid.is_some(),
            agreed_posting_campaign_term: item.posting_campaign_uuid.as_ref().map(|_| true),
            raw_body: item.body.clone(),
        };
        fc.raw_frontmatter = fc.to_mapping();
        fc
    }

    pub fn to_mapping(&self) -> Mapping {
        let mut map = Mapping::new();
        insert_key(&mut map, "title", Value::String(self.title.clone()));
        insert_key(
            &mut map,
            "tags",
            Value::Sequence(self.tags.iter().map(|t| Value::String(t.clone())).collect()),
        );
        insert_key(&mut map, "private", Value::Bool(self.secret));
        insert_key(
            &mut map,
            "updated_at",
            Value::String(self.updated_at.clone()),
        );
        insert_key(
            &mut map,
            "id",
            match &self.id {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            },
        );
        insert_key(
            &mut map,
            "organization_url_name",
            match &self.organization_url_name {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            },
        );
        insert_key(&mut map, "slide", Value::Bool(self.slide));
        insert_key(&mut map, "ignorePublish", Value::Bool(self.ignore_publish));

        if self.has_posting_campaign_uuid || self.posting_campaign_uuid.is_some() {
            insert_key(
                &mut map,
                "posting_campaign_uuid",
                match &self.posting_campaign_uuid {
                    Some(s) => Value::String(s.clone()),
                    None => Value::Null,
                },
            );
        }
        if let Some(agreed) = self.agreed_posting_campaign_term {
            insert_key(
                &mut map,
                "agreed_posting_campaign_term",
                Value::Bool(agreed),
            );
        }
        map
    }

    pub fn to_save_string(&self) -> Result<String, QiitaError> {
        Ok(stringify_matter(&self.raw_body, &self.to_mapping())?)
    }

    /// Upstream `FileContent.equals`: compares content & metadata EXCEPT `id` and `updated_at`.
    pub fn equals(&self, other: &Self) -> bool {
        let self_tags_is_array = matches!(
            get_key(&self.raw_frontmatter, "tags"),
            Some(Value::Sequence(_))
        );
        let other_tags_is_array = matches!(
            get_key(&other.raw_frontmatter, "tags"),
            Some(Value::Sequence(_))
        );
        if !self_tags_is_array || !other_tags_is_array {
            return false;
        }
        self.organization_url_name == other.organization_url_name
            && self.title == other.title
            && self.tags == other.tags
            && self.secret == other.secret
            && normalize_body(&self.raw_body) == normalize_body(&other.raw_body)
            && self.slide == other.slide
            && self.ignore_publish == other.ignore_publish
            && self.posting_campaign_uuid == other.posting_campaign_uuid
            && self.agreed_posting_campaign_term.unwrap_or(false)
                == other.agreed_posting_campaign_term.unwrap_or(false)
    }

    pub fn is_older_than(&self, other: &Self) -> bool {
        let (Ok(a), Ok(b)) = (
            DateTime::parse_from_rfc3339(&self.updated_at),
            DateTime::parse_from_rfc3339(&other.updated_at),
        ) else {
            return false;
        };
        a < b
    }
}

fn normalize_body(body: &str) -> &str {
    body.trim_end_matches('\n')
}

#[derive(Debug, Clone)]
pub struct QiitaItem {
    pub id: Option<String>,
    pub title: String,
    pub tags: Vec<String>,
    pub secret: bool,
    pub updated_at: String,
    pub organization_url_name: Option<String>,
    pub raw_body: String,
    pub name: String,
    pub modified: bool,
    pub is_older_than_remote: bool,
    pub items_show_path: String,
    pub published: bool,
    pub item_path: String,
    pub slide: bool,
    pub ignore_publish: bool,
    pub posting_campaign_uuid: Option<String>,
    pub agreed_posting_campaign_term: bool,
    pub raw_frontmatter: Mapping,
}

impl QiitaItem {
    pub fn to_post_request(&self) -> PostItemRequest {
        PostItemRequest {
            body: self.raw_body.clone(),
            title: self.title.clone(),
            tags: self
                .tags
                .iter()
                .map(|name| ApiTag {
                    name: name.clone(),
                    versions: vec![],
                })
                .collect(),
            private: self.secret,
            organization_url_name: self.organization_url_name.clone(),
            slide: self.slide,
            posting_campaign_uuid: self.posting_campaign_uuid.clone(),
            agreed_posting_campaign_term: if self.posting_campaign_uuid.is_some() {
                Some(self.agreed_posting_campaign_term)
            } else {
                None
            },
        }
    }

    pub fn parent_segments(&self) -> Vec<String> {
        let mut parts: Vec<String> = self.name.split('/').map(String::from).collect();
        if !parts.is_empty() {
            parts.pop();
        }
        parts
    }
}

/// Tier 1: Frontmatter type validation matching `src/lib/check-frontmatter-type.ts`.
pub fn check_frontmatter_type(data: &Mapping) -> Vec<String> {
    let mut errors = Vec::new();

    // title: null or string
    if let Some(v) = get_key(data, "title")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("titleは文字列で入力してください".to_string());
    }

    // tags: Array
    if !matches!(get_key(data, "tags"), Some(Value::Sequence(_))) {
        errors.push("tagsは配列で入力してください".to_string());
    }

    // private: boolean
    if !matches!(get_key(data, "private"), Some(Value::Bool(_))) {
        errors.push("privateの設定はtrue/falseで入力してください".to_string());
    }

    // updated_at: null or string
    if let Some(v) = get_key(data, "updated_at")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("updated_atは文字列で入力してください".to_string());
    }

    // id: null or string
    if let Some(v) = get_key(data, "id")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("idは文字列で入力してください".to_string());
    }

    // organization_url_name: null or string
    if let Some(v) = get_key(data, "organization_url_name")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("organization_url_nameは文字列で入力してください".to_string());
    }

    // slide: boolean
    if !matches!(get_key(data, "slide"), Some(Value::Bool(_))) {
        errors.push(
            "slideの設定はtrue/falseで入力してください（破壊的な変更がありました。詳しくはリリースをご確認ください https://github.com/increments/qiita-cli/releases/tag/v0.5.0）"
                .to_string(),
        );
    }

    // posting_campaign_uuid: undefined, null, or string
    if let Some(v) = get_key(data, "posting_campaign_uuid")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("posting_campaign_uuidは文字列で入力してください".to_string());
    }

    // agreed_posting_campaign_term: undefined or boolean
    if let Some(v) = get_key(data, "agreed_posting_campaign_term")
        && !matches!(v, Value::Bool(_))
    {
        errors.push("agreed_posting_campaign_termの設定はtrue/falseで入力してください".to_string());
    }

    errors
}

/// Tier 2: Value validation matching `validateItem` in `src/lib/validators/item-validator.ts`.
pub fn validate_item(item: &QiitaItem) -> Vec<String> {
    let mut errors = Vec::new();
    if item.title.is_empty() {
        errors.push("タイトルを入力してください".to_string());
    }
    if item.raw_body.trim().is_empty() {
        errors.push("本文を入力してください".to_string());
    }
    if item.tags.iter().any(|t| t.is_empty()) {
        errors.push("タグを入力してください".to_string());
    }
    if item.tags.is_empty() || item.tags.len() > 5 {
        errors.push("タグは1つ以上、5つ以内で指定してください".to_string());
    }
    if item.secret && item.organization_url_name.is_some() {
        errors.push("限定共有記事にOrganizationを紐付けることはできません".to_string());
    }
    if item.posting_campaign_uuid.is_some() && !item.agreed_posting_campaign_term {
        errors.push(
            "キャンペーンに参加するには規約への同意が必要です。規約を確認のうえ、frontmatterにagreed_posting_campaign_term: trueを設定してください（規約URLはposting-campaignsコマンドで確認できます）"
                .to_string(),
        );
    }
    if item.secret && item.posting_campaign_uuid.is_some() {
        errors.push("限定共有記事にキャンペーンを紐付けることはできません".to_string());
    }
    errors
}

/// 3-tier publish validation matching `validatePublishItem`.
pub fn validate_publish_item(item: &QiitaItem, force: bool) -> Vec<String> {
    let type_errors = check_frontmatter_type(&item.raw_frontmatter);
    if !type_errors.is_empty() {
        return type_errors;
    }
    let val_errors = validate_item(item);
    if !val_errors.is_empty() {
        return val_errors;
    }
    if !force && item.is_older_than_remote {
        return vec!["内容がQiita上の記事より古い可能性があります".to_string()];
    }
    Vec::new()
}

#[derive(Debug, Clone)]
pub struct ArticleRepo {
    root_path: PathBuf,
    remote_path: PathBuf,
}

impl ArticleRepo {
    pub fn build(items_root_dir: &Path) -> Result<Self, QiitaError> {
        let root_path = items_root_dir.join("public");
        let remote_path = root_path.join(".remote");
        fs::create_dir_all(&root_path)?;
        fs::create_dir_all(&remote_path)?;
        Ok(Self {
            root_path,
            remote_path,
        })
    }

    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    pub fn remote_path(&self) -> &Path {
        &self.remote_path
    }

    fn item_file_path(&self, basename: &str) -> PathBuf {
        self.root_path.join(format!("{basename}.md"))
    }

    fn remote_file_path(&self, id: &str) -> PathBuf {
        self.remote_path.join(format!("{id}.md"))
    }

    pub fn exists_basename(&self, basename: &str) -> bool {
        self.item_file_path(basename).exists()
    }

    pub fn list_basenames(&self) -> Result<Vec<String>, QiitaError> {
        if !self.root_path.exists() {
            return Ok(Vec::new());
        }
        let mut basenames = Vec::new();
        for entry in WalkDir::new(&self.root_path)
            .into_iter()
            .filter_entry(|e| {
                // Skip .remote directory
                !(e.depth() == 1 && e.file_name() == ".remote")
            })
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            if let Ok(rel) = entry.path().strip_prefix(&self.root_path)
                && is_local_markdown_filename(rel)
            {
                let s = rel.to_string_lossy().replace('\\', "/");
                if let Some(stem) = s.strip_suffix(".md") {
                    basenames.push(stem.to_string());
                }
            }
        }
        basenames.sort();
        Ok(basenames)
    }

    fn load_remote_content(&self, id: &str) -> Option<ArticleFileContent> {
        let path = self.remote_file_path(id);
        let raw = fs::read_to_string(path).ok()?;
        Some(ArticleFileContent::parse(&raw))
    }

    pub fn load_item_by_basename(&self, basename: &str) -> Result<Option<QiitaItem>, QiitaError> {
        let path = self.item_file_path(basename);
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path)?;
        if is_slide_markdown(&raw) {
            return Ok(None);
        }
        let local = ArticleFileContent::parse(&raw);
        let remote = local
            .id
            .as_deref()
            .and_then(|id| self.load_remote_content(id));

        let modified = match &remote {
            Some(r) => !local.equals(r),
            None => true,
        };
        let is_older_than_remote = match &remote {
            Some(r) => local.is_older_than(r),
            None => false,
        };
        let published = remote.is_some();
        let items_show_path = match &local.id {
            Some(id) => format!("/items/{id}"),
            None => format!("/items/show?basename={}", urlencoding::encode(basename)),
        };

        Ok(Some(QiitaItem {
            id: local.id,
            title: local.title,
            tags: local.tags,
            secret: local.secret,
            updated_at: local.updated_at,
            organization_url_name: local.organization_url_name,
            raw_body: local.raw_body,
            name: basename.to_string(),
            modified,
            is_older_than_remote,
            items_show_path,
            published,
            item_path: path.to_string_lossy().to_string(),
            slide: local.slide,
            ignore_publish: local.ignore_publish,
            posting_campaign_uuid: local.posting_campaign_uuid,
            agreed_posting_campaign_term: local.agreed_posting_campaign_term.unwrap_or(false),
            raw_frontmatter: local.raw_frontmatter,
        }))
    }

    pub fn load_items(&self) -> Result<Vec<QiitaItem>, QiitaError> {
        let basenames = self.list_basenames()?;
        let mut items = Vec::new();
        for b in basenames {
            if let Some(item) = self.load_item_by_basename(&b)? {
                items.push(item);
            }
        }
        Ok(items)
    }

    pub fn load_item_by_item_id(&self, id: &str) -> Result<Option<QiitaItem>, QiitaError> {
        let items = self.load_items()?;
        Ok(items.into_iter().find(|i| i.id.as_deref() == Some(id)))
    }

    pub fn create_new_article(&self, basename: Option<&str>) -> Result<Option<String>, QiitaError> {
        let target_basename = match basename {
            Some(b) => {
                if self.exists_basename(b) {
                    return Ok(None);
                }
                b.to_string()
            }
            None => {
                let mut found = None;
                for i in 1..=999 {
                    let candidate = format!("newArticle{i:03}");
                    if !self.exists_basename(&candidate) {
                        found = Some(candidate);
                        break;
                    }
                }
                match found {
                    Some(c) => c,
                    None => return Ok(None),
                }
            }
        };

        let title = Path::new(&target_basename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&target_basename);
        let fc = ArticleFileContent::empty(title);
        let path = self.item_file_path(&target_basename);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, fc.to_save_string()?)?;
        Ok(Some(target_basename))
    }

    /// Updates `id` in an existing local file (used right after POST /api/v2/items).
    pub fn update_item_uuid(&self, basename: &str, uuid: &str) -> Result<(), QiitaError> {
        let path = self.item_file_path(basename);
        let raw = fs::read_to_string(&path)?;
        let mut fc = ArticleFileContent::parse(&raw);
        fc.id = Some(uuid.to_string());
        fs::write(&path, fc.to_save_string()?)?;
        Ok(())
    }

    /// Syncs a remote `ApiItem` to `.remote/<id>.md` and conditionally updates the local file.
    pub fn save_item(&self, item: &ApiItem, force_update: bool) -> Result<(), QiitaError> {
        let new_remote_fc = ArticleFileContent::from_api_item(item);
        let prev_remote_fc = self.load_remote_content(&item.id);

        // Find existing local file with matching id
        let existing_local = self.load_item_by_item_id(&item.id)?;
        let (local_path, should_update_local) = match existing_local {
            None => (self.item_file_path(&item.id), true),
            Some(local_item) => {
                let path = self.item_file_path(&local_item.name);
                if force_update {
                    (path, true)
                } else {
                    let local_raw = fs::read_to_string(&path).ok();
                    let local_fc = local_raw.as_deref().map(ArticleFileContent::parse);
                    let unchanged = match (&prev_remote_fc, &local_fc) {
                        (Some(pr), Some(lf)) => pr.equals(lf),
                        _ => false,
                    };
                    (path, unchanged)
                }
            }
        };

        // Always update .remote mirror
        let remote_path = self.remote_file_path(&item.id);
        if let Some(parent) = remote_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&remote_path, new_remote_fc.to_save_string()?)?;

        if should_update_local {
            if let Some(parent) = local_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&local_path, new_remote_fc.to_save_string()?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_and_validates_article() {
        let dir = tempdir().unwrap();
        let repo = ArticleRepo::build(dir.path()).unwrap();
        let name = repo.create_new_article(None).unwrap().unwrap();
        assert_eq!(name, "newArticle001");

        let item = repo.load_item_by_basename(&name).unwrap().unwrap();
        assert_eq!(item.title, "newArticle001");
        assert!(!item.published);
        assert!(item.modified);

        // Empty tag fails tier 2 validation
        let errs = validate_publish_item(&item, false);
        assert!(errs.iter().any(|e| e.contains("タグを入力してください")));
    }

    #[test]
    fn frontmatter_type_errors_are_detected() {
        let content = "---\ntitle: 123\ntags: rust\nprivate: \"false\"\nupdated_at: ''\nid: null\norganization_url_name: null\nslide: \"no\"\n---\nbody\n";
        let fc = ArticleFileContent::parse(content);
        let errs = check_frontmatter_type(&fc.raw_frontmatter);
        assert_eq!(errs.len(), 4);
    }

    #[test]
    fn sync_does_not_overwrite_modified_local_unless_forced() {
        let dir = tempdir().unwrap();
        let repo = ArticleRepo::build(dir.path()).unwrap();
        let api_item = ApiItem {
            id: "abc123".into(),
            title: "Original".into(),
            body: "# Hello".into(),
            tags: vec![ApiTag {
                name: "Rust".into(),
                versions: vec![],
            }],
            private: false,
            organization_url_name: None,
            coediting: false,
            created_at: "2026-01-01T00:00:00+09:00".into(),
            updated_at: "2026-01-01T00:00:00+09:00".into(),
            slide: false,
            posting_campaign_uuid: None,
        };
        repo.save_item(&api_item, false).unwrap();

        // Locally edit
        let local_path = repo.root_path().join("abc123.md");
        let edited = fs::read_to_string(&local_path)
            .unwrap()
            .replace("# Hello", "# Local Edit");
        fs::write(&local_path, edited).unwrap();

        // Remote updates without force -> local stays edited
        let mut updated_api = api_item.clone();
        updated_api.body = "# Remote Update".into();
        updated_api.updated_at = "2026-01-02T00:00:00+09:00".into();
        repo.save_item(&updated_api, false).unwrap();

        let item = repo.load_item_by_item_id("abc123").unwrap().unwrap();
        assert!(item.raw_body.contains("# Local Edit"));
        assert!(item.is_older_than_remote);

        // Force update -> local overwritten
        repo.save_item(&updated_api, true).unwrap();
        let item2 = repo.load_item_by_item_id("abc123").unwrap().unwrap();
        assert!(item2.raw_body.contains("# Remote Update"));
        assert!(!item2.modified);
    }
}

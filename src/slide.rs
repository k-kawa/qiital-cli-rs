use std::fs;
use std::path::{Path, PathBuf};

use chrono::DateTime;
use serde_yaml::{Mapping, Value};
use walkdir::WalkDir;

use crate::api::{ApiSlide, PostSlideRequest, SlideVisibility};
use crate::article::{is_local_markdown_filename, is_slide_markdown};
use crate::errors::QiitaError;
use crate::frontmatter::{get_key, insert_key, parse_matter, stringify_matter};

const RESERVED_KEYS: &[&str] = &[
    "title",
    "id",
    "updated_at",
    "description",
    "ignorePublish",
    "visibility",
];

const VALID_VISIBILITY_TYPES: &[&str] = &["public", "only_me", "url", "members_only"];
const DEFAULT_SUBDIR: &str = "slides";

#[derive(Debug, Clone)]
pub struct SlideFileContent {
    pub raw_frontmatter: Mapping,
    pub title: String,
    pub id: Option<String>,
    pub updated_at: Option<String>,
    pub description: Option<String>,
    pub ignore_publish: bool,
    pub visibility: SlideVisibility,
    pub marp_frontmatter: Mapping,
    pub raw_body: String,
}

fn extract_marp_frontmatter(data: &Mapping) -> Mapping {
    let mut out = Mapping::new();
    for (k, v) in data {
        if let Value::String(ks) = k
            && RESERVED_KEYS.contains(&ks.as_str())
        {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    out
}

fn parse_visibility(val: Option<&Value>) -> SlideVisibility {
    if let Some(Value::Mapping(m)) = val {
        let visibility_type = match get_key(m, "type") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let url_names = match get_key(m, "url_names") {
            Some(Value::Sequence(seq)) => Some(
                seq.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
            ),
            _ => None,
        };
        SlideVisibility {
            visibility_type,
            url_names,
        }
    } else {
        SlideVisibility {
            visibility_type: String::new(),
            url_names: None,
        }
    }
}

fn visibility_to_yaml(vis: &SlideVisibility) -> Value {
    let mut m = Mapping::new();
    insert_key(&mut m, "type", Value::String(vis.visibility_type.clone()));
    if let Some(names) = &vis.url_names {
        insert_key(
            &mut m,
            "url_names",
            Value::Sequence(names.iter().map(|s| Value::String(s.clone())).collect()),
        );
    }
    Value::Mapping(m)
}

impl SlideFileContent {
    pub fn parse(content: &str) -> Self {
        let parsed = parse_matter(content);
        let data = &parsed.data;

        let title = match get_key(data, "title") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let id = match get_key(data, "id") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let updated_at = match get_key(data, "updated_at") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let description = match get_key(data, "description") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        };
        let ignore_publish = matches!(get_key(data, "ignorePublish"), Some(Value::Bool(true)));
        let visibility = parse_visibility(get_key(data, "visibility"));
        let marp_frontmatter = extract_marp_frontmatter(data);

        Self {
            raw_frontmatter: parsed.data,
            title,
            id,
            updated_at,
            description,
            ignore_publish,
            visibility,
            marp_frontmatter,
            raw_body: parsed.content,
        }
    }

    pub fn empty(title: &str) -> Self {
        let mut marp_fm = Mapping::new();
        insert_key(&mut marp_fm, "marp", Value::Bool(true));
        insert_key(&mut marp_fm, "theme", Value::String("default".into()));

        let mut fc = Self {
            raw_frontmatter: Mapping::new(),
            title: title.to_string(),
            id: None,
            updated_at: None,
            description: Some(String::new()),
            ignore_publish: false,
            visibility: SlideVisibility {
                visibility_type: "public".into(),
                url_names: None,
            },
            marp_frontmatter: marp_fm,
            raw_body: "# Title\n\n---\n\n# Page 2".to_string(),
        };
        fc.raw_frontmatter = fc.to_mapping();
        fc
    }

    pub fn from_api_slide(slide: &ApiSlide, local_ignore_publish: bool) -> Self {
        let parsed = parse_matter(&slide.markdown);
        let mut marp_fm = extract_marp_frontmatter(&parsed.data);
        insert_key(&mut marp_fm, "marp", Value::Bool(true));

        let mut fc = Self {
            raw_frontmatter: Mapping::new(),
            title: slide.title.clone(),
            id: Some(slide.uuid.clone()),
            updated_at: Some(slide.updated_at.clone()),
            description: slide.description_markdown.clone(),
            ignore_publish: local_ignore_publish,
            visibility: slide.visibility.clone(),
            marp_frontmatter: marp_fm,
            raw_body: parsed.content,
        };
        fc.raw_frontmatter = fc.to_mapping();
        fc
    }

    pub fn to_mapping(&self) -> Mapping {
        let mut map = Mapping::new();
        insert_key(&mut map, "title", Value::String(self.title.clone()));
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
            "updated_at",
            match &self.updated_at {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            },
        );
        insert_key(
            &mut map,
            "description",
            match &self.description {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            },
        );
        insert_key(&mut map, "ignorePublish", Value::Bool(self.ignore_publish));
        insert_key(&mut map, "visibility", visibility_to_yaml(&self.visibility));

        for (k, v) in &self.marp_frontmatter {
            map.insert(k.clone(), v.clone());
        }
        map
    }

    pub fn to_save_string(&self) -> Result<String, QiitaError> {
        Ok(stringify_matter(&self.raw_body, &self.to_mapping())?)
    }

    /// Markdown sent to Qiita Slide API: strips the 6 reserved keys, keeping only `marp_frontmatter`.
    pub fn to_markdown(&self) -> Result<String, QiitaError> {
        Ok(stringify_matter(&self.raw_body, &self.marp_frontmatter)?)
    }

    pub fn equals(&self, other: &Self) -> bool {
        let md_eq = match (self.to_markdown(), other.to_markdown()) {
            (Ok(a), Ok(b)) => a.trim_end_matches('\n') == b.trim_end_matches('\n'),
            _ => false,
        };
        self.title == other.title
            && self.description.as_deref().unwrap_or("")
                == other.description.as_deref().unwrap_or("")
            && self.ignore_publish == other.ignore_publish
            && self.visibility == other.visibility
            && md_eq
    }

    pub fn is_older_than(&self, other: &Self) -> bool {
        let (Some(a_str), Some(b_str)) = (&self.updated_at, &other.updated_at) else {
            return false;
        };
        let (Ok(a), Ok(b)) = (
            DateTime::parse_from_rfc3339(a_str),
            DateTime::parse_from_rfc3339(b_str),
        ) else {
            return false;
        };
        a < b
    }

    pub fn theme(&self) -> Option<String> {
        match get_key(&self.marp_frontmatter, "theme") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QiitaSlide {
    pub id: Option<String>,
    pub title: String,
    pub updated_at: Option<String>,
    pub description: Option<String>,
    pub ignore_publish: bool,
    pub visibility: SlideVisibility,
    pub marp_frontmatter: Mapping,
    pub raw_body: String,
    pub name: String,
    pub modified: bool,
    pub is_older_than_remote: bool,
    pub slides_show_path: String,
    pub published: bool,
    pub slide_path: String,
    pub raw_frontmatter: Mapping,
    pub theme: Option<String>,
}

impl QiitaSlide {
    pub fn to_markdown(&self) -> Result<String, QiitaError> {
        Ok(stringify_matter(&self.raw_body, &self.marp_frontmatter)?)
    }

    pub fn to_post_request(&self) -> Result<PostSlideRequest, QiitaError> {
        Ok(PostSlideRequest {
            title: self.title.clone(),
            body: self.to_markdown()?,
            description: self.description.clone().unwrap_or_default(),
            visibility: self.visibility.clone(),
        })
    }
}

/// Tier 1: Frontmatter type checks matching `checkSlideFrontmatterType`.
pub fn check_slide_frontmatter_type(data: &Mapping) -> Vec<String> {
    let mut errors = Vec::new();

    if let Some(v) = get_key(data, "title")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("titleは文字列で入力してください".to_string());
    }
    if let Some(v) = get_key(data, "id")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("idは文字列で入力してください".to_string());
    }
    if let Some(v) = get_key(data, "updated_at")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("updated_atは文字列で入力してください".to_string());
    }
    if let Some(v) = get_key(data, "description")
        && !matches!(v, Value::Null | Value::String(_))
    {
        errors.push("descriptionは文字列で入力してください".to_string());
    }
    if let Some(v) = get_key(data, "ignorePublish")
        && !matches!(v, Value::Bool(_))
    {
        errors.push("ignorePublishは真偽値で入力してください".to_string());
    }

    let vis_valid = match get_key(data, "visibility") {
        Some(Value::Mapping(m)) => match get_key(m, "type") {
            Some(Value::String(t)) => VALID_VISIBILITY_TYPES.contains(&t.as_str()),
            _ => false,
        },
        _ => false,
    };
    if !vis_valid {
        errors.push(
            "visibility.typeはpublic, only_me, url, members_onlyのいずれかで入力してください"
                .to_string(),
        );
    }

    errors
}

/// Tier 2: Value validation matching `validateSlide`.
pub fn validate_slide(slide: &QiitaSlide) -> Vec<String> {
    let mut errors = Vec::new();
    if slide.title.is_empty() {
        errors.push("タイトルを入力してください".to_string());
    }
    if slide.raw_body.trim().is_empty() {
        errors.push("本文を入力してください".to_string());
    }
    errors
}

/// 3-tier publish validation matching `validatePublishSlide`.
pub fn validate_publish_slide(slide: &QiitaSlide, force: bool) -> Vec<String> {
    let type_errors = check_slide_frontmatter_type(&slide.raw_frontmatter);
    if !type_errors.is_empty() {
        return type_errors;
    }
    let val_errors = validate_slide(slide);
    if !val_errors.is_empty() {
        return val_errors;
    }
    if !force && slide.is_older_than_remote {
        return vec!["内容がQiita上のスライドより古い可能性があります".to_string()];
    }
    Vec::new()
}

#[derive(Debug, Clone)]
pub struct SlideRepo {
    root_path: PathBuf,
    remote_path: PathBuf,
}

impl SlideRepo {
    pub fn build(items_root_dir: &Path) -> Self {
        let root_path = items_root_dir.join("public");
        let remote_path = root_path.join(".remote");
        Self {
            root_path,
            remote_path,
        }
    }

    fn slide_file_path(&self, basename: &str) -> PathBuf {
        self.root_path.join(format!("{basename}.md"))
    }

    fn remote_file_path(&self, uuid: &str) -> PathBuf {
        self.remote_path.join(format!("{uuid}.md"))
    }

    pub fn exists_basename(&self, basename: &str) -> bool {
        self.slide_file_path(basename).exists()
    }

    pub fn list_basenames(&self) -> Result<Vec<String>, QiitaError> {
        if !self.root_path.exists() {
            return Ok(Vec::new());
        }
        let mut basenames = Vec::new();
        for entry in WalkDir::new(&self.root_path)
            .into_iter()
            .filter_entry(|e| !(e.depth() == 1 && e.file_name() == ".remote"))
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

    fn load_remote_content(&self, uuid: &str) -> Option<SlideFileContent> {
        let path = self.remote_file_path(uuid);
        let raw = fs::read_to_string(path).ok()?;
        Some(SlideFileContent::parse(&raw))
    }

    pub fn load_slide_by_basename(&self, basename: &str) -> Result<Option<QiitaSlide>, QiitaError> {
        let path = self.slide_file_path(basename);
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path)?;
        if !is_slide_markdown(&raw) {
            return Ok(None);
        }
        let local = SlideFileContent::parse(&raw);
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
        let published = local.id.is_some();
        let slides_show_path = match &local.id {
            Some(id) => format!("/slides/{id}"),
            None => format!("/slides/show?basename={}", urlencoding::encode(basename)),
        };
        let theme = local.theme();

        Ok(Some(QiitaSlide {
            id: local.id,
            title: local.title,
            updated_at: local.updated_at,
            description: local.description,
            ignore_publish: local.ignore_publish,
            visibility: local.visibility,
            marp_frontmatter: local.marp_frontmatter,
            raw_body: local.raw_body,
            name: basename.to_string(),
            modified,
            is_older_than_remote,
            slides_show_path,
            published,
            slide_path: path.to_string_lossy().to_string(),
            raw_frontmatter: local.raw_frontmatter,
            theme,
        }))
    }

    pub fn load_slides(&self) -> Result<Vec<QiitaSlide>, QiitaError> {
        let basenames = self.list_basenames()?;
        let mut slides = Vec::new();
        for b in basenames {
            if let Some(slide) = self.load_slide_by_basename(&b)? {
                slides.push(slide);
            }
        }
        Ok(slides)
    }

    pub fn load_slide_by_id(&self, uuid: &str) -> Result<Option<QiitaSlide>, QiitaError> {
        let slides = self.load_slides()?;
        Ok(slides.into_iter().find(|s| s.id.as_deref() == Some(uuid)))
    }

    pub fn create_new_slide(&self, basename: Option<&str>) -> Result<Option<String>, QiitaError> {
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
                    let candidate = format!("{DEFAULT_SUBDIR}/newSlide{i:03}");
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
        let fc = SlideFileContent::empty(title);
        let path = self.slide_file_path(&target_basename);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, fc.to_save_string()?)?;
        Ok(Some(target_basename))
    }

    pub fn update_slide_frontmatter(
        &self,
        basename: &str,
        id: &str,
        updated_at: &str,
    ) -> Result<(), QiitaError> {
        let path = self.slide_file_path(basename);
        let raw = fs::read_to_string(&path)?;
        let mut fc = SlideFileContent::parse(&raw);
        fc.id = Some(id.to_string());
        fc.updated_at = Some(updated_at.to_string());
        fs::write(&path, fc.to_save_string()?)?;
        Ok(())
    }

    pub fn save_slide(&self, slide: &ApiSlide, force_update: bool) -> Result<(), QiitaError> {
        let existing_local = self.load_slide_by_id(&slide.uuid)?;
        let local_ignore_publish = existing_local
            .as_ref()
            .map(|s| s.ignore_publish)
            .unwrap_or(false);
        let new_remote_fc = SlideFileContent::from_api_slide(slide, local_ignore_publish);
        let prev_remote_fc = self.load_remote_content(&slide.uuid);

        let (local_path, should_update_local) = match existing_local {
            None => (
                self.slide_file_path(&format!("{DEFAULT_SUBDIR}/{}", slide.uuid)),
                true,
            ),
            Some(local_slide) => {
                let path = self.slide_file_path(&local_slide.name);
                if force_update {
                    (path, true)
                } else {
                    let local_raw = fs::read_to_string(&path).ok();
                    let local_fc = local_raw.as_deref().map(SlideFileContent::parse);
                    let unchanged = match (&prev_remote_fc, &local_fc) {
                        (Some(pr), Some(lf)) => pr.equals(lf),
                        _ => false,
                    };
                    (path, unchanged)
                }
            }
        };

        let remote_path = self.remote_file_path(&slide.uuid);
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
    fn creates_and_strips_reserved_keys_in_to_markdown() {
        let dir = tempdir().unwrap();
        let repo = SlideRepo::build(dir.path());
        let name = repo.create_new_slide(None).unwrap().unwrap();
        assert_eq!(name, "slides/newSlide001");

        let slide = repo.load_slide_by_basename(&name).unwrap().unwrap();
        assert_eq!(slide.title, "newSlide001");
        assert_eq!(slide.theme.as_deref(), Some("default"));
        assert!(validate_publish_slide(&slide, false).is_empty());

        let md = slide.to_markdown().unwrap();
        assert!(md.contains("marp: true"));
        assert!(md.contains("theme: default"));
        assert!(!md.contains("ignorePublish"));
        assert!(!md.contains("visibility"));
    }
}

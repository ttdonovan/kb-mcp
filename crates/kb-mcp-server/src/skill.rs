//! Serves kb-core's `search` skill over MCP's Skills extension (SEP-2640).
//!
//! The skill is one embedded file, so rmcp's `SkillCatalog`, which reads a
//! folder, does not fit: a release binary has no folder beside it. The
//! listing and its digest are built once, at startup.

use anyhow::Result;
use rmcp::ErrorData;
use rmcp::model::{
    GetSkillResult, ListResourcesResult, ListSkillsResult, ReadResourceResult, Resource,
    ResourceContents, Skill, SkillFrontmatter, SkillResource, SkillResources,
};

use kb_core::skill;

const MARKDOWN: &str = "text/markdown";

pub struct ServedSkill {
    skill: Skill,
    listing: Resource,
}

impl ServedSkill {
    pub fn new() -> Result<Self> {
        let frontmatter = skill::frontmatter()?;
        let bytes = skill::SKILL_MD.as_bytes();
        let size = u64::try_from(bytes.len())?;
        let listing = Resource::new(skill::URI, &frontmatter.name)
            .with_description(&frontmatter.description)
            .with_mime_type(MARKDOWN)
            .with_size(size);
        let skill = Skill::new(
            skill::URI,
            SkillFrontmatter::new(frontmatter.name, frontmatter.description),
            SkillResources::Files(vec![SkillResource::from_bytes(skill::URI, bytes)]),
        );
        skill.validate()?;
        Ok(Self { skill, listing })
    }

    pub fn list_skills(&self) -> ListSkillsResult {
        ListSkillsResult::with_all_items(vec![self.skill.clone()])
    }

    pub fn get_skill(&self, uri: &str) -> Result<GetSkillResult, ErrorData> {
        if uri == self.skill.uri {
            Ok(GetSkillResult::new(self.skill.clone()))
        } else {
            Err(ErrorData::invalid_params(
                format!("unknown skill {uri}"),
                None,
            ))
        }
    }

    pub fn list_resources(&self) -> ListResourcesResult {
        ListResourcesResult::with_all_items(vec![self.listing.clone()])
    }

    pub fn read_resource(&self, uri: &str) -> Result<ReadResourceResult, ErrorData> {
        if uri == self.skill.uri {
            Ok(ReadResourceResult::new(vec![
                ResourceContents::text(skill::SKILL_MD, uri).with_mime_type(MARKDOWN),
            ]))
        } else {
            Err(ErrorData::resource_not_found(
                format!("no resource {uri}"),
                None,
            ))
        }
    }
}

//! Builds clean, grouped install plans from a user's selected tool IDs.

use crate::manifest::{InstallMethod, ToolCatalog, ToolStatus};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub pacman: Vec<String>,
    pub aur: Vec<String>,
    pub flatpak: Vec<String>,
    pub appimages: Vec<(String, String)>,
    pub skipped_notices: Vec<String>,
}

impl InstallPlan {
    pub fn build(catalog: &ToolCatalog, selected_ids: &[&str]) -> Result<Self, String> {
        let mut plan = Self::default();
        for &id in selected_ids {
            let tool = catalog
                .find(id)
                .ok_or_else(|| format!("unknown tool id '{id}'"))?;

            if tool.status != ToolStatus::Available {
                plan.skipped_notices.push(format!(
                    "{} ({:?}): {}",
                    tool.name, tool.status, tool.description
                ));
                continue;
            }

            match tool.method {
                InstallMethod::Pacman => plan.pacman.push(tool.package.clone()),
                InstallMethod::Aur => plan.aur.push(tool.package.clone()),
                InstallMethod::Flatpak => plan.flatpak.push(tool.package.clone()),
                InstallMethod::AppImage => {
                    plan.appimages.push((tool.id.clone(), tool.package.clone()));
                }
                InstallMethod::External | InstallMethod::Planned => {
                    plan.skipped_notices.push(format!(
                        "{} ({:?}): {}",
                        tool.name, tool.method, tool.description
                    ));
                }
            }
        }
        Ok(plan)
    }

    pub fn render_commands(&self) -> Vec<String> {
        let mut cmds = Vec::new();
        if !self.pacman.is_empty() {
            cmds.push(format!("sudo pacman -S --needed {}", self.pacman.join(" ")));
        }
        if !self.aur.is_empty() {
            cmds.push(format!("paru -S --needed {}", self.aur.join(" ")));
        }
        if !self.flatpak.is_empty() {
            cmds.push(format!(
                "flatpak install -y flathub {}",
                self.flatpak.join(" ")
            ));
        }
        for (id, url) in &self.appimages {
            cmds.push(format!(
                "# AppImage ({id}): {}",
                crate::executor::appimage_install_command(id, url)
            ));
        }
        cmds
    }
}

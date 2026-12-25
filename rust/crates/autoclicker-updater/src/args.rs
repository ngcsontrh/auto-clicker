use std::path::Path;

pub const PID_OPTION: &str = "--pid";
pub const ZIP_OPTION: &str = "--zip";
pub const TARGET_OPTION: &str = "--target";
pub const EXE_OPTION: &str = "--exe";
pub const CLEANUP_OPTION: &str = "--cleanup";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateArguments {
    pub process_id: u32,
    pub package_path: String,
    pub target_directory: String,
    pub executable_name: String,
    pub cleanup_directory: Option<String>,
}

impl UpdateArguments {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut process_id: u32 = 0;
        let mut package_path: Option<String> = None;
        let mut target_directory: Option<String> = None;
        let mut executable_name: Option<String> = None;
        let mut cleanup_directory: Option<String> = None;

        let mut i = 0;
        while i < args.len() {
            let option = &args[i];
            if i + 1 >= args.len() {
                return Err(format!("Missing value for option '{option}'."));
            }
            let value = &args[i + 1];
            i += 2;

            match option.as_str() {
                PID_OPTION => {
                    process_id = value
                        .parse::<u32>()
                        .map_err(|_| format!("Invalid process ID '{value}'."))?;
                }
                ZIP_OPTION => package_path = Some(value.clone()),
                TARGET_OPTION => target_directory = Some(value.clone()),
                EXE_OPTION => executable_name = Some(value.clone()),
                CLEANUP_OPTION => cleanup_directory = Some(value.clone()),
                other => return Err(format!("Unknown option '{other}'.")),
            }
        }

        let package_path = package_path
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Missing required --zip option.".to_string())?;
        let target_directory = target_directory
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Missing required --target option.".to_string())?;
        let executable_name = executable_name
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Missing required --exe option.".to_string())?;

        if executable_name.contains('/') || executable_name.contains('\\') {
            return Err(
                "The --exe option must be a file name without directory segments.".to_string(),
            );
        }
        let file_name = Path::new(&executable_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if file_name != executable_name {
            return Err(
                "The --exe option must be a file name without directory segments.".to_string(),
            );
        }

        Ok(Self {
            process_id,
            package_path,
            target_directory,
            executable_name,
            cleanup_directory: cleanup_directory.filter(|s| !s.trim().is_empty()),
        })
    }

    #[cfg(test)]
    pub fn build_arg_list(&self) -> Vec<String> {
        let mut list = vec![
            PID_OPTION.to_string(),
            self.process_id.to_string(),
            ZIP_OPTION.to_string(),
            self.package_path.clone(),
            TARGET_OPTION.to_string(),
            self.target_directory.clone(),
            EXE_OPTION.to_string(),
            self.executable_name.clone(),
        ];
        if let Some(cleanup) = &self.cleanup_directory {
            if !cleanup.trim().is_empty() {
                list.push(CLEANUP_OPTION.to_string());
                list.push(cleanup.clone());
            }
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_arguments_and_roundtrips() {
        let raw = vec![
            "--pid".to_string(),
            "1234".to_string(),
            "--zip".to_string(),
            "/tmp/update.zip".to_string(),
            "--target".to_string(),
            "/opt/autoclicker".to_string(),
            "--exe".to_string(),
            "autoclicker-desktop".to_string(),
            "--cleanup".to_string(),
            "/tmp/staging".to_string(),
        ];
        let parsed = UpdateArguments::parse(&raw).unwrap();
        assert_eq!(parsed.process_id, 1234);
        assert_eq!(parsed.build_arg_list(), raw);
    }

    #[test]
    fn rejects_directory_traversal_in_exe_name() {
        let raw = vec![
            "--zip".to_string(),
            "update.zip".to_string(),
            "--target".to_string(),
            "/opt/app".to_string(),
            "--exe".to_string(),
            "../evil".to_string(),
        ];
        assert!(UpdateArguments::parse(&raw).is_err());
    }
}

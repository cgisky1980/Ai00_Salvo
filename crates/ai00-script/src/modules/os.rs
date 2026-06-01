use anyhow::Result;

pub fn shell_allowed(enable_shell: bool) -> bool {
    enable_shell
}

pub fn exec_command(_cmd: &str, enable_shell: bool) -> Result<String> {
    if !enable_shell {
        return Err(anyhow::anyhow!("Security: shell commands are disabled"));
    }
    Err(anyhow::anyhow!("shell execution not implemented"))
}
import type { ProviderUsage } from "../types";

interface CliQuickGuide {
  step: string;
  command: string;
}

export function getCliQuickGuide(
  providerId: string,
  status: ProviderUsage["status"],
): CliQuickGuide {
  switch (providerId) {
    case "claude":
      return status === "expired"
        ? { step: "토큰 재로그인 (PowerShell)", command: "claude" }
        : {
            step: "설치 후 claude 실행 → /login",
            command: "irm https://claude.ai/install.ps1 | iex",
          };
    case "codex":
      return {
        step: "설치 후 브라우저 로그인",
        command: "npm i -g @openai/codex && codex login",
      };
    case "antigravity":
      return {
        step: "Antigravity CLI 설치 후 agy 실행 → Google 로그인",
        command: "irm https://antigravity.google/cli/install.ps1 | iex",
      };
    case "gemini":
      return {
        step: "Gemini CLI 설치 후 로그인 (개인 AI Pro는 위 Antigravity 사용)",
        command: "npm i -g @google/gemini-cli && gemini",
      };
    case "grok":
      return status === "expired"
        ? { step: "Grok 토큰 재로그인", command: "grok login" }
        : {
            step: "Grok Build CLI 설치 후 grok login",
            command: "irm https://x.ai/cli/install.ps1 | iex",
          };
    case "copilot":
      return {
        step: "GitHub CLI 로그인 (또는 VS Code Copilot 로그인)",
        command: "gh auth login",
      };
    default:
      return { step: "로컬 CLI 로그인", command: "" };
  }
}

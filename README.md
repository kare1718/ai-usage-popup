# AI Usage Popup

Windows 화면 구석에 항상 띄워두고 **Claude Code · OpenAI Codex · Gemini CLI** 한도와 **운영 서비스 API 비용**을 한눈에 확인하는 초경량 플로팅 팝업 위젯입니다. (Tauri 2 + React + Rust)

---

## 주요 기능

* **항상 위 플로팅 팝업 + 트레이 상주:** 작업 표시줄을 차지하지 않고 화면 우측 하단에 반투명 카드로 떠 있습니다.
* **미니 바 모드:** 상단 축소 버튼(또는 헤더 더블클릭)으로 `C 42% · X 24% · G 410K` 형태의 44px 한 줄 HUD로 접어둘 수 있습니다.
* **전역 토글 단축키:** 어느 창에서든 `Ctrl + Shift + U`로 즉시 숨김/표시 전환.
* **코딩 AI 자동 감지 (추가 로그인 불필요):**
  * **Claude Code:** Windows 자격 증명 관리자(`Claude Code-credentials`) 및 `%USERPROFILE%\.claude\.credentials.json` 중 최신 OAuth 토큰으로 5시간/주간 한도 조회 + `.claude\projects\**\*.jsonl` 로컬 토큰 집계 (만료 시 1클릭 `[갱신]` 지원)
  * **OpenAI Codex:** `%USERPROFILE%\.codex\auth.json` Live API 조회 + `.codex\sessions\**\rollout-*.jsonl` 오프라인 폴백 지원
  * **Antigravity / Gemini:** Antigravity 로컬 언어 서버 실시간 감지 + 공식 `agy` CLI 수동 `[조회]` (`Gemini` / `Claude·GPT` / `Argon` 5시간·주간 한도) + Gemini CLI 로컬 로그 폴백
* **운영 API 비용 카드 (선택):**
  * **내 서버 연동:** `/api/superadmin/usage-report/overview` 형식의 사용량 리포트 API 연결 (원화/달러/기능별 비중)
  * **공식 Admin API 연동:** Anthropic Admin Key / OpenAI Admin Key 직접 조회
* **임계치 Windows 알림:** 기본 75%(주의) / 90%(경고) 도달 시 윈도우 토스트 알림(창 리셋당 1회).

---

## 설치 및 실행 (Windows)

1. 우측 **Releases** 페이지에서 최신 버전을 다운로드합니다.
   * **설치 버전(권장):** `AI Usage Popup_0.1.0_x64-setup.exe` (또는 `.msi`)
   * **무설치 포터블:** `ai-usage-popup-portable.exe` (바로 더블클릭 실행)
2. 실행하면 화면 우측 하단에 팝업이 뜨고, PC에 로그인된 Claude Code / Codex / Gemini 사용량이 자동 표시됩니다.
3. Windows SmartScreen 경고가 뜨는 경우(개인 빌드 미서명): **추가 정보 → 실행**을 클릭하세요.

> Windows 10/11 기본 내장 WebView2 런타임을 사용합니다.

---

## 보안 원칙

* **외부 중계 서버 없음:** 내 PC에서 각 공식 API 또는 본인이 설정한 서버로만 직접 통신합니다.
* **로컬 CLI 토큰 읽기 전용:** Claude/Codex OAuth 리프레시 토큰을 절대 건드리지 않으므로 기존 CLI 로그인이 풀리지 않습니다.
* **시크릿 암호화 저장:** 설정에서 입력한 서버 토큰·Admin API 키는 `settings.json`에 저장하지 않고 **Windows 자격 증명 관리자(Credential Manager)**에 저장합니다.

---

## 로컬 개발 / 직접 빌드

```bash
npm install
npm run tauri dev     # 개발 모드 실행
npm run tauri build   # Windows 설치 파일 및 .exe 빌드
```

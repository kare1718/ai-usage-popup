# TEAM 강인 AI 조교들

Windows 화면 가장자리에 착 붙여두고 **Claude Code · OpenAI Codex · Antigravity · Gemini · Grok · GitHub Copilot** 한도와 **실시간 세션 목록**, **PC 리소스 · 프로세스 점유율**, **운영 서비스 API 비용**을 한눈에 확인하는 초경량 플로팅 팝업 위젯입니다. (Tauri 2 + React + Rust)

---

## 주요 기능 (v0.4.0)

* **실시간 PC 리소스 · 프로세스 점유율 모니터 (Win32 네이티브 초경량 측정):** 외부 PowerShell 호출 없이 Rust 네이티브 API로 3초마다 전체 **CPU · 메모리(RAM) 점유율**과 멀티 프로세스 앱 합산 점유율(`Chrome ×14`, `Claude Code`, `Antigravity`, `VS Code`, `OpenAI Codex` 등)을 실시간 표시합니다. **`전체 상위` / `AI 조교` 필터**와 **`CPU순` / `메모리순` 정렬**을 1클릭 전환할 수 있으며, 트레이로 숨기면 백그라운드 측정을 자동 일시정지해 CPU 점유율 0%를 유지합니다.
* **실시간 세션 목록 & 작업 완료 알림 (5초 간격 로컬 초경량 감지):** Claude Code · Codex · Antigravity · Gemini CLI · Grok에서 실행 중이거나 방금 끝난 **세션명(대화 제목)**을 각 카드에 최대 3개까지 표시합니다(`작업 중` / `완료`). 작업 중이던 세션이 끝나면 팝업이 트레이나 벽면에 숨어 있어도 **Windows 완료 알림**과 팝업 배너로 즉시 알려줍니다. *(외부 API 호출 없이 로컬 세션 파일만 초경량 읽기)*
* **완전 자동 업데이트 (클릭 불필요):** `team-kangin-ai-assistants-setup.exe` 설치 버전에서 새 버전이 출시되면 앱 시작 4초 후 및 1시간마다 확인하여 **자동으로 다운로드 → 조용히 설치 → 재실행**됩니다. (설정에서 켜기/끄기 가능)
* **공식 TEAM KANG:IN 로고 & 실시간 표정 반응형 도트 캐릭터 (AI 조교 6종):** 상단 헤더·미니 바·설정에 공식 TEAM KANG:IN 로고를 적용했으며, Claude(클로드 크랩) · Codex(에메랄드 봇) · Antigravity(블루 호버 봇) · Gemini(픽셀 스타) · Grok(쌍안테나 바이저 봇) · Copilot(파일럿 봇)이 사용량 구간(여유 / 주의 💧 / 임박 `!` / 대기 `z`)과 작업 상태에 따라 반응합니다.
* **높은 가독성 & 깔끔한 카드 UI:** AI 조교별 독립 다크 카드(좌측 굵은 선 제거), 굵고 선명한 퍼센트·게이지, 설정에서 **글자 크기(`보통` / `크게`)** 1클릭 전환 지원.
* **1클릭 CLI 자동 연결 & 구버전 자동 정리:** 설치 시 기존 `AI Usage Popup` 구버전을 자동으로 정리하며, 미연결 AI 카드나 설정에서 **`[자동 연결]`** 버튼을 누르면 PowerShell이 자동으로 열려 설치·로그인을 진행합니다.
* **모니터 벽 자석 스냅 & 벽면 자동 숨김 도크:**
  * 팝업을 모니터 좌/우/상/하 가장자리 근처로 드래그하면 작업 표시줄을 피해서 벽에 착 달라붙고 위치를 기억합니다(멀티 모니터 지원).
  * 상단 벽면 도크 아이콘을 켜면 마우스를 뗐을 때 12px 얇은 손잡이로 접히고, 벽면에 마우스를 올리면 즉시 펼쳐집니다.
* **코딩 AI 조교 자동 감지 (6종):**
  * **Claude Code:** 5시간 + 주간(전체/Opus/Sonnet) + 추가 사용량 한도, 최근 7일/30일 로컬 토큰 집계, 만료 시 1클릭 `[갱신]`
  * **OpenAI Codex:** 5시간 · 주간 한도 Live API 조회 + 로컬 `rollout-*.jsonl` 오프라인 폴백
  * **Antigravity:** 로컬 언어 서버 실시간 감지 + 공식 `agy` CLI 시작 시 1회 자동 조회 & 수동 `[조회]` (`Gemini` / `Claude·GPT` / `Argon` 5시간·주간)
  * **Gemini:** Gemini CLI OAuth 실시간 `Pro · Flash · Flash Lite` 한도(Workspace/기업 계정) + 로컬 세션 로그 집계 *(개인 Google AI Pro 계정은 Antigravity 카드에 자동 표시)*
  * **Grok (그록봇):** 공식 `Grok Build CLI`(`~/.grok/auth.json`) 실시간 SuperGrok 주간 크레딧 · 충전 잔액 · 제품별 비중 조회 + 로컬 세션 로그 폴백
  * **GitHub Copilot:** 월간 프리미엄 요청 · 채팅 잔여량 자동 조회 (`apps.json` / `gh hosts.yml`)
* **편의 기능:** 사용률(%) ↔ 잔여량(% 남음) 전환, 미연결 AI 자동 숨김, 사용량 요약 1클릭 클립보드 복사, 시스템 트레이 마우스 오버 실시간 요약, 단축키(`Ctrl+Shift+U` 토글 / `R` 새로고침 / `M` 미니 바 / `Esc` 숨김), 임계치 Windows 알림.

---

## 설치 및 자동 업데이트 (Windows)

1. 우측 **Releases** 페이지에서 최신 버전을 다운로드합니다.
   * **설치 버전(강력 권장 — 자동 업데이트 지원):** `team-kangin-ai-assistants-setup.exe`
   * **무설치 포터블(수동 교체용):** `team-kangin-ai-assistants-portable.exe`
2. 기존 `v0.1.x` 실행 중이라면 우측 하단 시스템 트레이 아이콘 우클릭 → **종료** 후 `setup.exe`를 설치합니다.
3. Windows SmartScreen 경고가 뜨는 경우(개인 빌드): **추가 정보 → 실행**을 클릭하세요.
4. `v0.3.1` 이상 설치 버전은 이후 새 버전이 나올 때마다 클릭 없이 자동으로 다운로드·설치·재실행됩니다.

> Windows 10/11 기본 내장 WebView2 런타임을 사용합니다.

---

## CLI 연결 가이드 (Windows PowerShell 기준)

팝업은 PC에 이미 로그인된 공식 CLI / 에디터 인증 정보를 **읽기 전용**으로 자동 감지합니다. 각 조교별 최초 연결 방법은 아래와 같습니다.

### 1. Claude Code (5시간 · 주간 한도)
1. **설치** (PowerShell, Node.js 불필요):
   ```powershell
   irm https://claude.ai/install.ps1 | iex
   ```
   *(또는 Node.js가 있다면 `npm install -g @anthropic-ai/claude-code`)*
2. **로그인**: 새 PowerShell 창을 열고 실행
   ```powershell
   claude
   ```
   프롬프트가 열리면 `/login` 입력 후 브라우저에서 Anthropic(Claude Pro/Max) 계정 로그인.
3. **연결 확인**: 로그인하면 Windows 자격 증명 관리자(`Claude Code-credentials`) 또는 `%USERPROFILE%\.claude\.credentials.json`에 저장되며, 팝업에서 새로고침(`R`) 시 5시간·주간 한도가 바로 표시됩니다. 토큰이 만료되면 팝업 우측 **`[갱신]`** 버튼을 누르세요.

### 2. OpenAI Codex (5시간 · 주간 한도)
1. **설치** (Node.js 18+ 필요):
   ```powershell
   npm install -g @openai/codex
   ```
2. **로그인**:
   ```powershell
   codex login
   ```
   브라우저에서 ChatGPT Plus / Pro 계정으로 로그인합니다.
3. **연결 확인**: `%USERPROFILE%\.codex\auth.json`이 생성되며 팝업에 즉시 연동됩니다.

### 3. Antigravity / Gemini (`agy` CLI)
Antigravity는 **방법 A(권장: 공식 `agy` CLI)** 또는 **방법 B(Antigravity 앱 실행 중 자동 감지)**로 연결됩니다.

1. **공식 `agy` CLI 설치** (PowerShell, 관리자 권한 불필요):
   ```powershell
   irm https://antigravity.google/cli/install.ps1 | iex
   ```
   *(CMD라면: `curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd && del install.cmd`)*
2. **PowerShell 창을 닫고 새로 연 뒤 설치 확인**:
   ```powershell
   agy --version
   ```
3. **로그인**:
   ```powershell
   agy
   ```
   `1. Google OAuth` 선택 → 브라우저에서 Google 계정 로그인 → 표시된 인증 코드를 터미널에 붙여넣기 → 테마/약관 동의 후 `/exit`로 종료.
4. **연결 확인**: 팝업을 새로고침하거나 Antigravity 줄 우측 **`[조회]`** 버튼을 클릭하면 `Gemini / Claude·GPT / Argon` 5시간·주간 한도가 표시됩니다. *(Google 정책 준수를 위해 자동 반복 폴링은 하지 않고 앱 시작 시 1회 + 수동 `[조회]` 시에만 호출합니다.)*

### 4. Gemini CLI (Workspace · 기업 계정 Pro/Flash 한도)
* **개인 Google AI Pro / Ultra 계정:** Google 정책상 위 **Antigravity (`agy`)** 카드에서 `Gemini 5시간 · 주간` 한도가 함께 표시됩니다.
* **Google Workspace · Code Assist 기업 계정:**
  ```powershell
  npm install -g @google/gemini-cli
  gemini
  ```
  브라우저 로그인 시 `%USERPROFILE%\.gemini\oauth_creds.json`을 읽어 `Pro · Flash · Flash Lite` 실시간 한도를 표시합니다.

### 5. Grok / 그록봇 (`Grok Build CLI` — SuperGrok · X Premium+)
1. **설치** (PowerShell):
   ```powershell
   irm https://x.ai/cli/install.ps1 | iex
   ```
2. **로그인**: 새 PowerShell 창을 열고 실행
   ```powershell
   grok login
   ```
   브라우저에서 X / SuperGrok 계정으로 로그인하면 `%USERPROFILE%\.grok\auth.json`이 생성되고 주간 크레딧·충전 잔액·제품별 비중이 자동 표시됩니다.

### 6. GitHub Copilot (월간 프리미엄 요청 · 채팅)
아래 둘 중 하나만 되어 있으면 자동 감지됩니다.
* **방법 A (VS Code / JetBrains 사용 중):** 에디터에서 GitHub Copilot 확장 로그인 (`%LOCALAPPDATA%\github-copilot\apps.json` 자동 감지)
* **방법 B (GitHub CLI):**
  ```powershell
  winget install --id GitHub.cli
  gh auth login
  ```
  *(GitHub.com → HTTPS → Login with a web browser 순서로 로그인)*

---

## 보안 원칙

* **외부 중계 서버 없음:** 내 PC에서 각 공식 API 또는 본인이 설정한 서버로만 직접 통신합니다.
* **로컬 CLI 토큰 읽기 전용:** OAuth 리프레시 토큰을 백그라운드에서 강제 재발급하지 않으므로 기존 CLI 로그인이 풀리지 않습니다.
* **시크릿 암호화 저장:** 설정에서 입력한 서버 토큰·Admin API 키는 `settings.json`에 저장하지 않고 **Windows 자격 증명 관리자(Credential Manager)**에 저장합니다.
* **업데이트 서명 검증:** 모든 자동 업데이트 패키지는 Ed25519 공개키 서명 검증을 통과해야만 설치됩니다.

---

## 로컬 개발 / 직접 빌드

```bash
npm install
npm run tauri dev     # 개발 모드 실행
npm run tauri build   # Windows 설치 파일 및 .exe 빌드
```

# 에이전트 지침

Claude Code, Codex 등 AI 코딩 도구가 이 저장소에서 작업할 때 따른다. 제품 전체의 규칙은 [FlowMat의 AGENTS.md](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/AGENTS.md)이고, 여기는 이 저장소에만 해당하는 것이다.

## 작성자 표기

- 커밋 메시지와 PR 본문에 AI 도구를 공동 작성자로 넣지 않는다(`Co-authored-by: Claude …` 등). AI 도구의 세션 링크와 "Generated with …" 문구도 넣지 않는다.
- 커밋의 author와 committer는 작업을 맡긴 사람의 Git 계정으로 한다. `.github/workflows/commit-attribution.yml`이 검사한다.

## 정본

- 의미의 정본은 FlowMat의 Java다. 여기의 Rust는 같은 입력에 같은 답을 내는 구현이다. 측정과 계약 테스트로 정본을 바꾸기로 정하기 전에는 Java를 따른다.
- 고정 입력(`*/fixtures`)은 FlowMat에서 가져온 사본이다. 여기서 손으로 고치지 않는다. `scripts/sync-fixtures.sh`로 가져오고 `FIXTURES_SOURCE`에 커밋을 남긴다.
- 의미를 바꾸면: FlowMat에서 Java를 먼저 고치고 답을 다시 쓴다 → 여기서 고정 입력을 가져와 Rust를 맞춘다 → 새 태그를 낸다 → FlowMat이 그 태그로 올리고 편집기 모듈을 다시 빌드한다.

## 지키는 것

- 편집기 모듈은 재현 빌드다. `flow-kernel/wasm/build.sh`의 경로 바꿔 붙이기(`/compute`, `/cargo`)와 `Cargo.toml`의 release 프로필, `rust-toolchain.toml`을 바꾸면 바이트가 바뀐다. 바꿀 때는 따로 PR로 하고 FlowMat의 모듈도 같이 올린다.
- 저장소 정리와 알고리즘 변경을 한 PR에 섞지 않는다.
- 검사를 끄거나 단정을 지워 초록을 만들지 않는다.
- 커밋·push·PR·merge는 사람이 맡겼을 때만 한다. force push와 태그 지우기는 따로 승인받는다.

## 검사

`README.md`의 "검사"를 모두 돌린다. CI(`ci.yml`)가 같은 것을 돈다.

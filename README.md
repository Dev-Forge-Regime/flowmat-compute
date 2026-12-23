# flowmat-compute

FlowMat의 순수 계산을 Rust 라이브러리로 둔 저장소다. 서비스가 아니라 라이브러리(crate와 WebAssembly 모듈)이고, 서버 쪽 계산의 정본은 FlowMat의 Java다([ADR-079](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-079-product-family.md) P2, [ADR-040](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-040-flow-kernel.md)).

| 크레이트 | 하는 일 |
|---|---|
| [`condition-expression`](condition-expression/README.md) | 공정 연결의 조건과 포트 검증 규칙에 쓰는 조건식 언어. Java `ConditionExpression`과 같은 답·오류 문구·위치 |
| [`flow-kernel`](flow-kernel/README.md) | 흐름의 의미: 포트 호환, 검증 32규칙, 경로 계산, 돌려 보기와 시간. 조건식 크레이트를 링크한다 |

## 어디서 왔나

2026-12-05에 FlowMat의 `compute/` 아래에서 Git 이력과 함께 옮겼다(`git filter-repo`, 경로만 바뀜). 옮긴 커밋들의 작성자와 날짜는 원래 것이다. 옮기면서 소스와 알고리즘은 바꾸지 않았다.

## 고정 입력

`*/fixtures`는 사본이다. 원본은 FlowMat에 있고 Java 테스트가 답을 쓴다. 어느 커밋에서 가져왔는지는 [`FIXTURES_SOURCE`](FIXTURES_SOURCE)에 있다. 바꿀 때는 FlowMat에서 Java를 먼저 고치고 답을 다시 쓴 뒤, 여기서 `scripts/sync-fixtures.sh <FlowMat 경로>`로 가져와 Rust를 맞춘다. 여기서 손으로 고치지 않는다.

## 검사

```bash
(cd condition-expression && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd flow-kernel && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd condition-expression && cargo build --locked --release --lib --target wasm32-unknown-unknown && node wasm/check-fixtures.mjs && node wasm/check-boundary.mjs)
(cd flow-kernel && cargo build --locked --release --lib --target wasm32-unknown-unknown && node wasm/check-fixtures.mjs && node wasm/check-boundary.mjs)
```

- `cargo test`는 고정 입력 대조와 함께 성질 기반 테스트(`tests/*properties.rs`, `proptest`)를 돈다. 아무 입력에서도 panic이 없는지, 십진수가 `BigDecimal`의 자릿수와 반올림을 지키는지, 검사가 나열 순서를 타지 않는지, 돌려 보기가 끝나고 양이 보존되는지를 본다.
- 성질마다 시도하는 입력 수는 `PROPTEST_CASES`로 정한다. 기본은 256개, CI는 5,000개다. 고친 뒤에는 로컬에서 크게 올려 한 번 돌린다(`PROPTEST_CASES=100000 cargo test --release --locked`).
- 실패하면 줄인 입력의 씨앗이 테스트 옆 `*.proptest-regressions`에 적힌다. 함께 커밋하면 다음부터 먼저 돈다.
- `wasm/check-boundary.mjs`는 깨진 UTF-8, 잘린 JSON, 빈 입력, 모양이 틀린 JSON을 WebAssembly 모듈에 넣어 trap 없이 답하는지 본다.

### 무작위 입력을 Java와 대조하기

고정 입력에 없는 입력에서도 두 쪽의 답이 같은지 본다. `scripts/java-cases.sh`가 성질 테스트의 생성기로 입력을 만들어 이쪽의 답과 함께 적고, FlowMat의 `KernelRandomCases*Test`가 Java로 답해 비교한다. 같은 시드와 개수는 늘 같은 파일이다.

```bash
scripts/java-cases.sh /tmp/cases 1 5000
```

```bash
cd <FlowMat>/flowmat_backend && ./gradlew test --tests '*KernelRandomCases*Test' -Dkernel.cases=/tmp/cases
```

`flow-kernel/README.md`의 "Java와 다른 곳"은 비교에서 빠진다. 그 밖의 차이가 나오면 작은 입력으로 줄여 원인을 찾고, 고친 뒤 고정 입력이나 `tests/java_answers.rs`에 남긴다.

툴체인은 각 크레이트의 `rust-toolchain.toml`(1.97.0, `wasm32-unknown-unknown`)이 정한다.

## 측정

`scripts/bench.sh`가 조건식(`condition-expression/examples/bench.rs`)과 흐름 검사(`flow-kernel/examples/bench.rs`)를 이 판의 고정 입력으로 재고 [`BENCHMARKS.md`](BENCHMARKS.md)에 붙일 한 줄을 낸다. 방법은 FlowMat `docs/operations/performance-baseline.md` §8이다. 크레이트 소스나 고정 입력을 바꾸는 PR은 merge 전에 줄을 더한다. CI는 숫자를 남기지 않고, `clippy --all-targets`로 측정 코드가 빌드되는지만 본다.

## 편집기 모듈과 판

- `flow-kernel/wasm/build.sh`가 편집기가 싣는 모듈을 `dist/flowmat_flow_kernel.wasm`에 만든다. 경로를 바꿔 붙이므로 같은 소스와 툴체인이면 어디서 빌드해도 같은 바이트다. 옮기기 전 FlowMat에서 만든 모듈과 바이트가 같다(660,071바이트, sha256 `d334e666…45fc6`).
- 판은 태그(`v0.1.0` …)로 낸다. FlowMat은 태그 하나를 고정해 쓰고, 그 태그의 재현 빌드가 자기가 커밋한 모듈과 같은지, 자기 고정 입력을 통과하는지 CI에서 본다.
- 의미를 바꾸는 판과 저장소·빌드 정리를 한 PR에 섞지 않는다.

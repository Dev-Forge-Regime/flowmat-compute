# flowmat-flow-kernel

FlowMat 흐름의 의미를 한 곳에 모을 Rust 크레이트다([ADR-040](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-040-flow-kernel.md)). 포트 호환, 조건식, 검증 32규칙, 경로 계산을 맡는다. 편집기는 WebAssembly로 그리는 즉시 검증하고 돌려 본다. 서버가 쓸지는 4주차에 잰다(결정 6). 그때까지 Java가 정본이다.

## 지금 하는 것

검증과 경로 계산 둘 다 Java와 같은 답을 낸다. `cargo test`가 고정 입력의 모든 그래프를 맞춘다.

| 모듈 | Java 원본 | 하는 일 |
|---|---|---|
| `validation` | `WorkflowValidationService.check`, `ConnectionContract` | 초안 검증 32규칙. 이슈의 코드·대상·메시지·근거·고치는 법·숨기는 경고·순서가 같다 |
| `routing` | `PublishedFlowRunGraphReader`, `FlowRunGraph`, `FlowRunPortContracts` | 발행된 판 읽기(실행할 수 있는 고리, [ADR-045](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-045-closed-loops.md)), 출력 하나가 나가는 연결마다 하는 일(이유·양·손실), 합류에 아직 올 수 있는 연결 수 |
| `schema` | `PortSchema` | 포트 스키마 읽기와 호환 |
| `ports` | `ProcessIoServiceImpl.validatePortValues`, `ResourceTypes` | 포트 값과 표준 자원 종류 |
| `decimal` | `BigDecimal` | 자리수(scale)를 지키는 십진수. 반올림은 HALF_UP, 출력은 `toPlainString`이다 |
| `graph` | Jackson 바인딩, Java 문자열 규칙 | 서버 응답 모양의 그래프 읽기. `trim`·`isBlank`·`equalsIgnoreCase`가 Java와 같다 |

- 조건식은 아직 `compute/condition-expression` 크레이트를 경로 의존성으로 쓴다. 이 크레이트로 흡수하는 것은 [월간 계획](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/status/MONTH-PLAN-2026-11-23.md) 2주차 3번이다.
- 노드 실행 정책(`nodePolicies`)과 실행 바인딩은 경로와 상관없으므로 읽지 않는다.
- 그래프의 선택 칸 둘(ADR-086 결정 8): `loopPasses`는 고리 한도이고, `nodeExecutors`에서는 `processId`와 `sideEffects`만 읽어 고리 위의 `EXTERNAL` 노드마다 `EXTERNAL_ON_LOOP` 경고를 낸다. 칸이 없으면 전과 같은 답이다.

돌려 보기의 답(`walk.json`의 `expected`, `walk` 모듈):

- Java 테스트가 그래프를 발행된 판으로 넣고 입력 하나로 그래프 실행을 시작한다.
- 사람이 보고하는 단계(합류가 아닌 계획된 단계)를 순서대로, 받은 것을 그대로 내놓은 것으로 완료한다. 모든 단계가 끝나면 실행을 마친다.
- 답에 남기는 것:
  - 실행 상태: `finished`, `failed`, 또는 `running`(보고가 거절됐거나 합류가 아직 기다림).
  - 단계마다 노드·상태·입력·출력·출처, 거절된 보고(`refused`), 실행 실패.
  - 손실·걸러진 연결·게이트웨이 경로 기록.
- 커널의 `walk`가 같은 일을 서버 없이 한다. 한 번의 완료는 서버처럼 한꺼번에 일어나고, 거절되면 그 완료는 없던 일이 된다.
- 고리는 서버처럼 돈다([ADR-045](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-045-closed-loops.md)). 한 바퀴마다 단계가 하나 더 생기고, 고리 위 공정은 발행된 판의 `loopPasses`단계까지다(없으면 10, [ADR-086](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-086-executor-flow-loops.md) 결정 5). 그다음으로 가는 연결은 `connection_filtered`(`loop_limit`, 그 연결의 손실을 빼기 전의 가려던 양)로 남는다.

돌려 보기의 시각(`time.json`의 `expected`, `schedule`·`time` 모듈, [ADR-041](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/architecture/adr/ADR-041-try-it-time.md)):

- 작업지시의 시간을 주면(`time`: 시작, 함께 일하는 구간, 설비·인력) 단계마다 `readyAt`, `scheduledAt`, `endedAt`, 기다리게 한 설비·인력(`held`)을 낸다.
- 규칙은 서버 라우터의 `FlowRunTiming`과 같다.
  - 지연은 끝난 때부터 센다. 게이트웨이를 지났으면 게이트웨이가 받은 때부터다.
  - 근무 시간 지연은 구간을 쌓는다. 구간이 모자라면 모든 시간으로 센다.
  - 근무 밖이면 다음 구간까지 기다린다. 합류는 가장 늦은 도착을 기다린다.
  - 시각은 마이크로초로 자른다.
- 걷기에서 단계는 시작할 수 있는 때 바로 끝난다. 게이트웨이는 바로 지나가고, 합류는 마지막 도착에 지나간다.
- 커널은 달력·시간대를 계산하지 않는다. 구간은 오프셋이 붙은 시각으로 받고, 시각은 `ISO_OFFSET_DATE_TIME`으로 쓴다.

## 편집기에서

편집기는 이 크레이트의 WebAssembly 모듈 `flowmat_frontend/src/shared/wasm/flowmat_flow_kernel.wasm` 하나를 싣는다. 크기는 635KB, gzip으로 189KB다(시각을 더하기 전 611KB). 작업 화면을 처음 열 때 늦게 싣는다.

- 이 모듈은 조건식 크레이트를 링크하므로 `check`·`evaluate`도 내보낸다. 조건식 입력칸의 검사(`conditionLanguage.ts`)도 같은 인스턴스를 쓴다.
- **그리는 대로 검사**(`useLiveValidation`, `LiveValidation.tsx`): 캔버스가 150ms 멈추면 검사한다.
  - 캔버스 보기 모델을 커널의 그래프로 바꿔(`toKernelGraph`) 단위 목록과 함께 넣는다.
  - "As drawn: N errors, M warnings" 한 줄을 늘 보이고, 누르면 이슈 목록이 열린다.
  - 캔버스의 공정 모서리와 연결 위에 이슈 수가 붙는다(`issueMarks.ts`). 내보낸 그림에는 넣지 않는다.
- **돌려 보기**(`TryFlowPanel.tsx`, `tryFlow.ts`): 수량·단위·속성을 넣고 "Run through"를 누르면 커널의 `walk`가 끝까지 따라간다.
  - 한 줄 결과: 끝까지 갔는지(잃은 양 포함), 어디서 멈췄는지(거절 이유), 어디서 실패했는지.
  - 단계 목록이 보인다. 누르면 그 공정을 고른다.
  - 캔버스의 각 연결에 도착한 양이 붙는다.
  - 그림이 바뀌면 결과를 지운다. 저장·발행·실행은 하지 않는다.
  - 서버의 "Check workflow"와 발행 전 검사는 그대로다.

| 함수 | 넣는 것 | 답 |
|---|---|---|
| `validate` | `{graph, knownUnits}` | `{errors, warnings, issues}`(서버 응답과 같음) |
| `route` | `{graph, probes: [{nodeId, output}], schemaVersion}` | `{error}` 또는 `{roots, delays, joins, probes: [{decisions} 또는 {error}]}` |
| `walk` | `{graph, input, schemaVersion, time?}` | `{error}` 또는 `{status, failure, steps, events}`(`walk.json`과 같음). `time`을 주면 `times`(`time.json`과 같음), 읽을 수 없으면 `timeError` |
| `check`, `evaluate` | 조건식 크레이트와 같음 | 조건식 크레이트와 같음 |

호스트가 `alloc`으로 받은 메모리에 UTF-8 JSON을 쓰고, 답은 JSON 텍스트의 포인터(상위 32비트)와 길이(하위 32비트)로 받아 `dealloc`으로 돌려준다.

소스를 바꾸면 모듈을 다시 만들어 함께 커밋한다. 어느 기계·어느 폴더에서 빌드해도 같은 바이트가 나오고, CI가 `--check`로 커밋된 모듈과 소스의 빌드를 비교한다. 같은 바이트가 나오는 이유는 둘이다.

- `compute/`가 Cargo 작업 공간 하나(`compute/Cargo.toml`, `Cargo.lock`, `target/`)다. 그래서 두 크레이트의 경로가 작업 공간 기준으로 해시된다.
- `wasm/build.sh`가 절대 경로를 바꿔 적는다.

```bash
wasm/build.sh
```

```bash
node wasm/check-fixtures.mjs
```

```bash
cd compute/flow-kernel
```

```bash
cargo test
```

## Java와 다른 곳

고정 입력과 성질 기반 테스트로 찾은 것이다. 모두 서버가 저장하는 값의 범위 밖이거나 사람이 그릴 법하지 않은 흐름이라 그대로 둔다. 바꾸려면 Java를 먼저 정한다.

- **아주 큰 지연.** 9,223,372,037초부터 Java는 나노초가 `long`을 넘쳐 지연이 음수가 되기도 한다. 커널은 넘치지 않고, `Instant`가 담는 마지막 시각에서 멈춘다. 저장되는 지연은 `numeric(10,2)`라 여기에 닿지 않는다.
- **시각 읽기.** 커널은 `+99:99` 같은 시차도 읽고 Java는 거절한다(±18:00까지, 분과 초는 59까지). `+09`, 소문자 `t`·`z`, 숫자 없는 소수점(`09:00:00.Z`), 네 자리가 넘는 연도는 Java만 읽는다. 서버는 `2026-12-21T09:00:00+09:00` 꼴로만 보낸다.
- **자리가 아주 많은 수.** `1e1000000`보다 큰 지수(음수 쪽도)는 비교하고 넘겨주기만 하고, 계산해야 하면 500으로 거절한다. `0e999999999`처럼 값이 0이어도 그렇다. Java는 이런 0을 0으로 나눈다. Java는 `1e10000000`을 약 10초 걸려 계산하고, `1e999999999`에서는 `ArithmeticException`이다.
- **지수로 적은 수가 합류의 단위일 때.** 단위 `1e2`를 커널은 Java 계산처럼 `1E+2`로 적는다. 서버의 실행은 입력을 DB(`jsonb`)에 저장하면서 `100`으로 바꾸므로 `100`이라고 답한다. 화면은 단위를 글로만 넣는다. 무작위 입력의 대조는 DB를 거치지 않으므로 이런 차이를 보지 못한다.

돌려 보기의 단계 수에는 상한이 없다. 합류 없이 갈래가 둘인 공정이 이어지면 단계가 갈 때마다 두 배가 된다(서버도 같다). 12번이면 8,191단계이고 WebAssembly에서 30초 남짓 걸린다.

## 고정 입력

| 파일 | 내용 | 누가 쓰나 |
|---|---|---|
| `fixtures/cases.json` | 손으로 고른 그래프 33개(고리와 실행기 포함): 문제없는 줄·게이트웨이·분할과 합류, 기본 경로 둘, 분할 몫 초과, 스키마 불일치(하나, 둘), 순환, 반올림으로 다 잃는 손실, 빈 흐름. 몇 개는 보낼 출력(`probes`)도 있다 | 사람 |
| `fixtures/validation.json` | 위의 그래프와 고정 시드(`20261123`)로 만든 그래프 160개, 각각에 `WorkflowValidationService`가 낸 답(`errors`, `warnings`, `issues`의 순서·근거·고치는 법·숨기는 경고), 알려진 단위(`context.knownUnits`) | `FlowKernelFixtureTest` |
| `fixtures/routing.json` | 위의 그래프와 고정 시드(`20261124`)로 만든 그래프 120개, 노드마다 보낼 출력, 실행 그래프(`FlowRunGraph`)의 답 | `FlowKernelRouteFixtureTest` |
| `fixtures/walk.json` | `routing.json`에서 판으로 읽히는 그래프 113개(지연은 뺀다, 고리 셋 포함)와 입력 하나씩. 서버가 실제로 돌린 그래프 실행의 결과다 | `FlowKernelWalkFixtureTest`(통합 테스트, 약 50초) |
| `fixtures/time.json` | `walk.json` 중 원래 그래프에 지연이 있는 67개. 시드(`20261221`)로 만든 시작 시각·구간·설비·인력과, 단계마다 `FlowRunTiming`이 낸 시각 | `FlowKernelTimeFixtureTest`(단위 테스트) |

- 그래프 하나는 `{processes, ports, connections}`이고, 필드 이름은 서버의 공정·포트·연결과 같다. 알려진 단위는 파일의 `context.knownUnits` 하나다. 표준 자원 종류는 커널에 고정한다(`ResourceTypes`와 같은 목록).
- 백엔드 테스트 `FlowKernelFixtureTest`가 Java의 지금 답이 파일과 같은지, 32규칙이 각각 한 번 이상 걸리는지 본다. 백엔드 CI는 이 폴더가 바뀌어도 돈다.

경로 계산의 답(`routing.json`의 `expected`):

- 그래프는 발행된 판(`schemaVersion` 3)으로 읽는다. 포트는 판의 이름 `processIos`로 들어간다. 읽지 못하면 `error`(`code`, `message`)다. 순환, 없는 공정, 범위 밖 손실률, 깨진 조건, 나머지가 둘인 분할 같은 것이다.
- 읽으면 다음을 낸다.
  - `roots`: 들어오는 연결이 없는 노드.
  - `delays`: 연결마다 지연 초와 근무 시간 기준 여부.
  - `joins`: 합류마다 시작 노드에서 아직 올 수 있는 연결 수.
  - `probes`: 출력마다 나가는 연결의 결정(`willRoute`, `reason`, `quantity`, `loss`) 또는 단계가 나아가지 못하는 이유(`error`).
- 숫자는 적힌 자리수 그대로다(`0.0000`, `2.50`). 서버가 판과 출력을 읽는 방식과 같다.
- 결정의 이유는 모두 한 번 이상 나온다: `first_match`, `default`, `condition_false`, `exclusive_not_chosen`, `default_not_needed`, `split`, `split_empty`, `loss_empty`. 이유 없는 보통 연결도 나온다. 테스트가 이것을 센다.

검사를 일부러 바꿨으면 Java의 답을 다시 쓰고, 바뀐 줄을 읽은 뒤 커널을 맞춘다.

```bash
cd flowmat_backend
```

```bash
./gradlew test --tests '*FlowKernel*' -Dflow.fixtures.update=true
```

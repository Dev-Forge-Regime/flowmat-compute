# FlowMat으로 넘길 것

`flowmat-kernel-random-cases.patch`는 무작위 입력에서 커널의 답을 Java와 비교하는 테스트다. FlowMat `641933aa` 위에서 만들었다. FlowMat이 가져가면 이 폴더를 지운다.

FlowMat 저장소의 루트에서 패치를 넣는다.

```bash
git apply <flowmat-compute>/handoff/flowmat-kernel-random-cases.patch
```

평소에 도는 작은 입력 묶음은 패치에 없다. FlowMat이 쓰는 판(`compute/COMPUTE_VERSION`)의 flowmat-compute에서 만든다. 시드 1, 60개씩이고 약 412KB다.

```bash
scripts/java-cases.sh <FlowMat>/flowmat_backend/src/test/resources/kernel-random-cases 1 60
```

```bash
cd <FlowMat>/flowmat_backend && ./gradlew test --tests '*KernelRandomCases*Test'
```

묶음의 답은 커널이 쓴 것이다. 합류의 글이 아닌 단위와 지수 2147483648을 고친 판(`fix/java-number-text`)부터 Java와 같다. 그 전 판의 답을 넣으면 테스트가 실패할 수 있다.

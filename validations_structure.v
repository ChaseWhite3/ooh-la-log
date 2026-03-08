From Stdlib Require Import List.

Inductive TestCall : Set :=
| TestCall_TC_001
| TestCall_TC_002
| TestCall_TC_003.

Inductive Requirement : Set :=
| Requirement_REQ_SYS_001
| Requirement_REQ_SYS_002
| Requirement_REQ_NET_007
| Requirement_REQ_NET_008.

Inductive ValidationResult : Set :=
| Pass
| Fail.

Inductive ReleaseVersion : Set :=
| ReleaseVersion_v2_3.

Inductive TestSuite : Set :=
| TestSuite_Regression_Suite_Alpha
| TestSuite_Regression_Suite_Beta.

Parameter SoundFor : TestCall -> Requirement -> Prop.

Record Layer2ValidationRecord := {
  produced_by : TestCall;
  references_requirement : Requirement;
  result_of : ValidationResult;
  release_of : ReleaseVersion;
  suite_of : TestSuite
}.

Definition Supports
  (v : Layer2ValidationRecord) (r : Requirement) : Prop :=
  references_requirement v = r /\
  result_of v = Pass /\
  SoundFor (produced_by v) r.

Definition RequirementSatisfiedIn
  (vals : list Layer2ValidationRecord)
  (r : Requirement)
  (rel : ReleaseVersion) : Prop :=
  exists v,
    In v vals /\
    Supports v r /\
    release_of v = rel.

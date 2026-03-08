Require Import validations_structure.
Require Import soundness_v2_3.
From Stdlib Require Import List.
Import ListNotations.

Definition Layer2Validation_1 : Layer2ValidationRecord := {|
  produced_by := TestCall_TC_001;
  references_requirement := Requirement_REQ_SYS_001;
  result_of := Pass;
  release_of := ReleaseVersion_v2_3;
  suite_of := TestSuite_Regression_Suite_Alpha
|}.

Definition Layer2Validation_2 : Layer2ValidationRecord := {|
  produced_by := TestCall_TC_001;
  references_requirement := Requirement_REQ_SYS_002;
  result_of := Pass;
  release_of := ReleaseVersion_v2_3;
  suite_of := TestSuite_Regression_Suite_Alpha
|}.

Definition Layer2Validation_3 : Layer2ValidationRecord := {|
  produced_by := TestCall_TC_002;
  references_requirement := Requirement_REQ_SYS_001;
  result_of := Pass;
  release_of := ReleaseVersion_v2_3;
  suite_of := TestSuite_Regression_Suite_Alpha
|}.

Definition Layer2Validation_4 : Layer2ValidationRecord := {|
  produced_by := TestCall_TC_003;
  references_requirement := Requirement_REQ_NET_007;
  result_of := Pass;
  release_of := ReleaseVersion_v2_3;
  suite_of := TestSuite_Regression_Suite_Beta
|}.

Definition Layer2Validation_5 : Layer2ValidationRecord := {|
  produced_by := TestCall_TC_003;
  references_requirement := Requirement_REQ_NET_008;
  result_of := Pass;
  release_of := ReleaseVersion_v2_3;
  suite_of := TestSuite_Regression_Suite_Beta
|}.

Definition all_v2_3_pass_validations : list Layer2ValidationRecord :=
  [ Layer2Validation_1
  ; Layer2Validation_2
  ; Layer2Validation_3
  ; Layer2Validation_4
  ; Layer2Validation_5
  ].

Theorem req_sys_001_satisfied_v2_3 :
  RequirementSatisfiedIn
    all_v2_3_pass_validations
    Requirement_REQ_SYS_001
    ReleaseVersion_v2_3.
Proof.
  exists Layer2Validation_1.
  split.
  - simpl. left. reflexivity.
  - split.
    + unfold Supports. cbn.
      split.
      * reflexivity.
      * split.
        -- reflexivity.
        -- exact SoundFor_TC_001_REQ_SYS_001.
    + reflexivity.
Qed.

// Fixes for mission 4. Each edit names a file, the procedure it is in, a short piece of text to find
// there, and our own text to put in its place. tools/fixes.js stops if a piece isn't found exactly once.
const flag = 'System04_StrikeFleetOnItsWay';
module.exports = [
  {
    name: 'fleet-hailed-early',
    about: "Hailing Poktarl's fleet before the distress call no longer fails the mission. A new flag remembers that the fleet was called after the distress call, whatever happened before.",
    edits: [
      { file: 'k04Sys4.ssi', find: 'variable  System04_CalledStrikeFleet := FALSE;', add: `variable  ${flag} := FALSE;` },
      { file: 'k04Sys4.ssi', find: 'call DialogueD21_01;', add: `${flag} := TRUE;` },
      { file: 'k04Sys4.ssi', procedure: 'System04_OnExit', find: 'obj08 != OBJECTIVEPASSED', replace: `${flag} == FALSE` },
      { file: 'k04Sys4.ssi', procedure: 'System04_OnExit', find: 'obj08 == OBJECTIVEPASSED', replace: `${flag} == TRUE` },
    ],
  },
  {
    name: 'halsey-skipped',
    about: 'Going straight to Schroeder without helping at Halsey now ends the mission as failed. Before, the rescue objective stayed undecided and the mission never ended.',
    edits: [
      {
        file: 'k04Sys6.ssi', procedure: 'System06_OnMissionEvaluateObjectives',
        find: 'if (obj03 == OBJECTIVE_STATE_DEFAULT) then',
        addBefore: 'if (obj05 == OBJECTIVE_STATE_DEFAULT) then\n   obj05 := OBJECTIVE_STATE_FAIL;',
      },
    ],
  },
];

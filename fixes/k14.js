// Fixes for mission 14. See k04.js for how an edit is written.
module.exports = [
  {
    name: 'korrok-enemies-left',
    about: 'Taking the freighters to Qitlh VaS while there are still enemies at Korrok now ends the mission as failed, the same as leaving the enemies at Chaj Daq does. Before, the objective to destroy them stayed undecided and the mission never ended. The check for a failed mission looked at the Chaj Daq objective twice and never at this one.',
    edits: [
      {
        file: 'k14Sys5.ssi', procedure: 'System05_OnMissionEvaluateObjectives',
        find: 'cin(Mission_EvaluateObjectives, 0);',
        addBefore: `if (obj09 == OBJECTIVEDEFAULT) then begin
   obj09 := OBJECTIVEFAILED;
   shipSetObjectiveState(hPlayerShip, OBJ09_NAME, obj09);
   shipSetObjectiveVisible(hPlayerShip, OBJ09_NAME, OBJECTIVE_VISIBLE);
end`,
      },
      {
        file: 'k14.ssl', procedure: 'Mission_EvaluateObjectives',
        find: 'or (obj08 >= OBJECTIVEPARTIALFAIL)\n      or (obj08 >= OBJECTIVEPARTIALFAIL)',
        replace: 'or (obj08 >= OBJECTIVEPARTIALFAIL)\n      or (obj09 >= OBJECTIVEPARTIALFAIL)',
      },
    ],
  },
];

// Fixes for mission 22. See k04.js for how these work.
module.exports = [
  {
    name: 'last-ship-captured',
    about: "Capturing the last of Melkor's ships at Quwotlh now counts, just as destroying it does. Before, the third objective stayed undecided and the mission never ended, because a captured ship gets a new number before the mission looks at it.",
    edits: [
      {
        file: 'k22Sys4.ssi', procedure: 'System4_OnShipCaptured',
        find: 'if Ship_IsInMask(hVictimShip, GROUP_M_MASK) then',
        addBefore: `if (not Ship_NumInMask(GROUP_M_MASK)) and (Objective3_eState == OBJECTIVE_STATE_DEFAULT) then
   begin
      Objective3_eState := OBJECTIVE_STATE_PASS;
      shipSetObjectiveState(PLAYERSHIP, OBJECTIVE3, Objective3_eState);
      cin(System4_GorkonHails, 4);
   end`,
      },
    ],
  },
];

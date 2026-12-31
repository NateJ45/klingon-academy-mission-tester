// Fixes for mission 6. See k04.js for how an edit is written.
module.exports = [
  {
    name: 'leave-resten',
    about: "The player can leave Resten again when they visit it too early. Before, the mission never let any ship warp out of Resten. That's right for the last battle, but anyone who went there before it was stuck with nothing to do, and the mission never ended.",
    edits: [
      {
        file: 'k06Sys5.ssi', procedure: 'System05_OnShipPreWarp',
        find: 'variable bResult := FALSE;',
        add: 'if (not System04_PlayerReceivedInterceptMessage) then bResult := TRUE;',
      },
    ],
  },
];

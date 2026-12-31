// Adds live control to a mission. While it runs, it follows the file ka-live.txt in the game's folder,
// does what each new line says, and logs what is going on in lines that start with LIVE.
// The commands are explained in docs/live-control.md.
const { addStart, values } = require('./hook.js');

function addLive(t) {
  const own = values(t);
  // two missions have nothing that listens for captures
  const capture = /procedure Ship_OnBoardedGeneric\b/i.test(t)
    ? 'call Ship_OnBoardedGeneric(hShip, hPlayerShip, 2147483648 bwor 10);'
    : 'debug("LIVE FAILED this mission does not listen for captures");';
  const mission = (/"(k\d\d)\.ssl"/i.exec(t)?.[1] ?? 'unknown').toLowerCase();
  const each = make => own.map(n => '   ' + make(n)).join('\n');
  return addStart(t, 'Live_Tick', 1) + `
////////////////////////////////////////////////////////////////////////
// LIVE CONTROL (not part of the game)
////////////////////////////////////////////////////////////////////////
variable Live_lLine := 1;
variable Live_lTick := 0;
variable Live_lWait := 0;
variable Live_lGoal := 0;
variable Live_lEnding := 0;
variable Live_lDivider := 0;
variable Live_lResume := 0;
variable Live_lUntil := 0;
variable Live_strUntil := "";
variable Live_strUntilIs := "";
variable Live_lMade := 0;
variable Live_strGoal := "";
variable Live_bWarp := FALSE;
variable Live_bMap := FALSE;

procedure Live_Get(variable strName) begin
   if (strName == "system") then return strCurrentSystem;
${each(n => `if (strName == "${n}") then return ${n};`)}
   return "no such value";
end

procedure Live_Set(variable strName, variable strValue) begin
   variable Value;
   Value := strValue;
   if (strValue == "TRUE") then Value := 1;
   else if (strValue == "FALSE") then Value := 0;
   else if ((("" + atoi(strValue)) + ".") == (strValue + ".")) then Value := atoi(strValue);
${each(n => `if (strName == "${n}") then ${n} := Value;`)}
   debug("LIVE value " + strName + "=" + Live_Get(strName));
end

procedure Live_Values begin
${each(n => `debug("LIVE value ${n}=" + ${n});`)}
   debug("LIVE values done");
end

procedure Live_Here(variable hShip) begin
   if (hShip == 0) then return FALSE;
   if (not validShipHandle(hShip)) then return FALSE;
   if (hShip == hPlayerShip) then return FALSE;
   if (shipGetStatus(shipGetIndex(hShip)) != 3) then return FALSE;
   return (GetSystemName(hShip) == GetSystemName(hPlayerShip));
end

procedure Live_Ship(variable strName) begin
   variable hShip;
   hShip := ShipFindFirst("????????");
   while (hShip != 0) do begin
      if (Live_Here(hShip)) then begin
         if (shipGetName(hShip) == strName) then return hShip;
      end
      hShip := ShipFindNext(hShip, "????????");
   end
   return 0;
end

procedure Live_Look begin
   variable hShip;
   debug("LIVE system " + strCurrentSystem);
   hShip := ShipFindFirst("????????");
   while (hShip != 0) do begin
      if (Live_Here(hShip)) then debug("LIVE ship " + shipGetIndex(hShip) + " " + Ship_Relationship(hShip, hPlayerShip) + " " + GetShipStat(hShip, "Hull") + " " + shipGetName(hShip));
      hShip := ShipFindNext(hShip, "????????");
   end
   debug("LIVE ships done");
end

procedure Live_DestroyEnemies begin
   variable hShip;
   variable hNext;
   hShip := ShipFindFirst("????????");
   while (hShip != 0) do begin
      hNext := ShipFindNext(hShip, "????????");
      if (Live_Here(hShip)) then begin
         if (Ship_Relationship(hShip, hPlayerShip) == 2) then begin
            debug("LIVE destroying " + shipGetName(hShip));
            shipWarpCoreBreach(hShip, 1.0, 0);
         end
      end
      hShip := hNext;
   end
end

// Made the way the missions make theirs: hidden, then named, placed and shown.
procedure Live_Spawn(variable strSide, variable strClass) begin
   variable hShip;
   variable lTeam;
   variable i := 0;
   lTeam := ShipGetJamTeam(hPlayerShip);
   if (strSide == "enemy") then begin
      while (i < 8) do begin
         if (GetTeamRelationship(i, ShipGetJamTeam(hPlayerShip)) == 2) then begin
            lTeam := i;
            i := 8;
         end
         i += 1;
      end
   end
   hShip := LoadShipState(strClass, SHIPHIDDEN);
   if (not validShipHandle(hShip)) then begin
      debug("LIVE FAILED there is no ship class " + strClass);
      return;
   end
   Live_lMade += 1;
   ShipName(hShip, "Extra " + Live_lMade);
   ShipSetIndex(hShip, "9999" + (1000 + Live_lMade));
   ShipSetIdentified(hShip, TRUE);
   MoveTo(hShip, strCurrentSystem, -1);
   MoveObject(hShip, GetPos(hPlayerShip, 0) + 2000, GetPos(hPlayerShip, 1), GetPos(hPlayerShip, 2) + 2000);
   ShipSetJamTeam(hShip, lTeam);
   ShipSetHidden(hShip, FALSE);
   if (strSide == "enemy") then begin
      ShipSetFriendly(hShip, FALSE);
      AICommandWith2Arg("Attack", hShip, hPlayerShip);
   end
   else ShipSetFriendly(hShip, TRUE);
   debug("LIVE made Extra " + Live_lMade + ", a " + strClass);
end

// Warps the way a player does, so ships that follow the player come along.
procedure Live_Warp begin
   AICommandWith2Arg("LoadPowerMacro", hPlayerShip, 7);
   SetWarpName(hPlayerShip, Live_strGoal, -1);
   // the map screen gives only the system, and the game picks the place
   if (Live_bMap) then warpnow(hPlayerShip, Live_strGoal, -1);
   else AICommandWith5Arg("WarpToLocationInAnotherSystem", hPlayerShip, Live_strGoal, 3000000, 1000, 3000000);
end

// Lines after "# live control" were sent while playing. A mission that starts later must not do them again.
procedure Live_Start begin
   variable strLine;
   Live_lResume := 1;
   strLine := GetLineFromFile("ka-live.txt", 1);
   while (strLine != "EOF") do begin
      if (strLine == "# live control") then Live_lDivider := Live_lResume;
      Live_lResume += 1;
      strLine := GetLineFromFile("ka-live.txt", Live_lResume);
   end
   debug("LIVE playing ${mission}");
   debug("LIVE systems " + lstSystems);
end

procedure Live_Do(variable strLine) begin
   variable strVerb;
   variable strRest := "";
   variable strFirst := "";
   variable strMore := "";
   variable hShip;
   if (strlen(strLine) == 0) then return;
   if (GetSubString(strLine, 0, 0) == "#") then return;
   debug("LIVE does " + strLine);
   strVerb := GetNthWordInString(strLine, 0);
   if (strlen(strLine) > (strlen(strVerb) + 1)) then begin
      strRest := GetSubString(strLine, strlen(strVerb) + 1, strlen(strLine) - 1);
      strFirst := GetNthWordInString(strRest, 0);
      if (strlen(strRest) > (strlen(strFirst) + 1)) then strMore := GetSubString(strRest, strlen(strFirst) + 1, strlen(strRest) - 1);
   end
   if (strVerb == "jump") then begin
      Live_strGoal := strRest;
      Live_lGoal := 0;
      Live_bWarp := FALSE;
      MoveTo(hPlayerShip, strRest, -1);
   end
   else if (strVerb == "warp") or (strVerb == "mapwarp") then begin
      Live_strGoal := strRest;
      Live_lGoal := 0;
      Live_bWarp := TRUE;
      Live_bMap := (strVerb == "mapwarp");
      call Live_Warp;
   end
   // like the button on the helm screen: goes with whatever power and throttle the ship has
   else if (strVerb == "engage") then warpnow(hPlayerShip, strRest, -1);
   else if (strVerb == "power") then AICommandWith2Arg("LoadPowerMacro", hPlayerShip, atoi(strRest) - 1);
   // the exact spot the number menu picks, for a system name of one word: flyto Janus 14020397 545376 8559800
   else if (strVerb == "flyto") then
      AICommandWith5Arg("WarpToLocationInAnotherSystem", hPlayerShip, strFirst, atoi(GetNthWordInString(strLine, 2)), atoi(GetNthWordInString(strLine, 3)), atoi(GetNthWordInString(strLine, 4)));
   // a warp inside this system: hop 13454712 -20309 8559800
   else if (strVerb == "hop") then
      AICommandWith4Arg("WarpToLocationInSameSystem", hPlayerShip, atoi(strFirst), atoi(GetNthWordInString(strLine, 2)), atoi(GetNthWordInString(strLine, 3)));
   else if (strVerb == "notimelimit") then CloseMissionDeadline;
   else if (strVerb == "wait") then Live_lWait := atoi(strRest);
   else if (strVerb == "ending") then Live_lEnding := atoi(strRest);
   else if (strVerb == "until") then begin
      Live_strUntil := strFirst;
      Live_strUntilIs := strMore;
      Live_lUntil := 180;
   end
   else if (strVerb == "set") then call Live_Set(strFirst, strMore);
   else if (strVerb == "expect") then begin
      if (("" + Live_Get(strFirst)) == strMore) then debug("LIVE ok " + strFirst + " is " + strMore);
      else debug("LIVE FAILED " + strFirst + " is " + Live_Get(strFirst) + " and should be " + strMore);
   end
   else if (strVerb == "objective") then begin
      shipSetObjectiveState(hPlayerShip, strMore, atoi(strFirst));
      debug("OBJECTIVE " + strMore + "=" + strFirst);
   end
   else if (strVerb == "only") then begin
      if (strRest != "${mission}") and (Live_lLine < Live_lResume) then Live_lLine := Live_lResume;
   end
   else if (strVerb == "values") then call Live_Values;
   else if (strVerb == "look") then call Live_Look;
   else if (strVerb == "speed") then SetGameSpeed(1.2 * atoi(strRest));
   // slows the clock, so each frame covers less game time, as at a high frame rate: slow 4 at 60 frames is like 240
   else if (strVerb == "slow") then SetGameSpeed(1.2 / atoi(strRest));
   else if (strVerb == "safe") then ShipSetInvulnerable(hPlayerShip, strRest != "off");
   else if (strVerb == "spawn") then call Live_Spawn(strFirst, strMore);
   else if (strLine == "destroy enemies") then call Live_DestroyEnemies;
   else if (strVerb == "destroy") or (strVerb == "wreck") or (strVerb == "capture") or (strVerb == "near") or (strVerb == "hail") then begin
      hShip := Live_Ship(strRest);
      // a hail reaches ships in other systems too
      if (hShip == 0) and (strVerb == "hail") then hShip := FindObj(strRest);
      if (hShip == 0) then debug("LIVE FAILED there is no ship " + strRest + " here");
      else if (strVerb == "destroy") then shipWarpCoreBreach(hShip, 1.0, 0);
      else if (strVerb == "wreck") then shipHulkifyShip(hShip, -1);   // -1: always leaves a wreck
      else if (strVerb == "near") then MoveObject(hPlayerShip, GetPos(hShip, 0) + 2000, GetPos(hShip, 1), GetPos(hShip, 2) + 2000);
      else if (strVerb == "hail") then call OnPlayerUseComm(hShip, 2);
      // what the game calls when 10 marines of the player's ship have taken a ship
      else ${capture}
   end
   else if (strVerb == "done") then debug("LIVE DONE");
   else debug("LIVE FAILED unknown command " + strVerb);
end

procedure Live_Tick begin
   variable strLine;
   if (validShipHandle(hPlayerShip)) then begin
      if (Live_lTick == 0) then call Live_Start;
      if ((Live_lTick % 5) == 0) then call Live_Look;
      Live_lTick += 1;
      if (Live_strGoal != "") then begin
         Live_lGoal += 1;
         if (strCurrentSystem == Live_strGoal) and (Live_lGoal > 3) then begin
            debug("LIVE arrived at " + Live_strGoal);
            Live_strGoal := "";
         end
         // the warp drive may not be ready yet: ask again, as a player would
         else if (Live_bWarp) and ((Live_lGoal % 20) == 0) and (Live_lGoal < 200) then call Live_Warp;
         else if ((Live_lGoal > 60) and (not Live_bWarp)) or (Live_lGoal > 260) then begin
            debug("LIVE FAILED never arrived at " + Live_strGoal);
            Live_strGoal := "";
         end
      end
      else if (Live_lWait > 0) then Live_lWait -= 1;
      else if (Live_lUntil > 0) then begin
         Live_lUntil -= 1;
         if (("" + Live_Get(Live_strUntil)) == Live_strUntilIs) then begin
            debug("LIVE ok " + Live_strUntil + " became " + Live_strUntilIs);
            Live_lUntil := 0;
         end
         else if (Live_lUntil == 0) then debug("LIVE FAILED " + Live_strUntil + " is " + Live_Get(Live_strUntil) + " and never became " + Live_strUntilIs);
      end
      else if (Live_lEnding > 0) then begin
         Live_lEnding -= 1;
         if (Live_bOver) then begin
            debug("LIVE ok the mission got an ending");
            Live_lEnding := 0;
         end
         else if (Live_lEnding == 0) then debug("LIVE FAILED no ending came");
      end
      else begin
         strLine := GetLineFromFile("ka-live.txt", Live_lLine);
         while (strLine != "EOF") do begin
            Live_lLine += 1;
            if (Live_lDivider > 0) and (Live_lLine == (Live_lDivider + 1)) then Live_lLine := Live_lResume;
            call Live_Do(strLine);
            if (Live_strGoal != "") or (Live_lWait > 0) or (Live_lUntil > 0) or (Live_lEnding > 0) then strLine := "EOF";
            else strLine := GetLineFromFile("ka-live.txt", Live_lLine);
         end
      end
   end
   AddTimeDelayCallback(Live_Tick, 1);
end
`;
}
module.exports = { addLive };

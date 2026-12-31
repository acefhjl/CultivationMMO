#!/usr/bin/env python3
"""Index conversation entry points, not their contents, from the same .sym
files as gen_gen1_symbols.py. Usage: gen_gen1_dialogue.py RED_DIR YELLOW_DIR.

A map may point at a routine rather than at words. Pair known routines with
an opening message at generation time, never by scanning executable bytes in
someone's cartridge. Stateful conversations are handled separately in Rust.
"""
from pathlib import Path
import sys

from gen_gen1_symbols import read_sym

# Labels that matter to the opening quest. Tuples: (Red/Blue, Yellow).
INTRO = {
    'mom': 'RedsHouse1FMomText',
    'wake': '_RedsHouse1FMomWakeUpText',
    'rest': '_RedsHouse1FMomYouShouldRestText',
    'rested': '_RedsHouse1FMomLookingGreatText',
    'tv': 'RedsHouse1FTVText',
    'movie': '_RedsHouse1FTVStandByMeMovieText',
    'wrong_side': '_RedsHouse1FTVWrongSideText',
    'guide': 'PalletTownOakText',
    'stop': '_PalletTownOakHeyWaitDontGoOutText',
    'warning': ('_PalletTownOakItsUnsafeText', '_PalletTownOakComeWithMe'),
    'professor': 'OaksLabOak1Text',
    'entrance': 'OaksLabOak2Text',
    'rival': 'OaksLabRivalText',
    'waiting': '_OaksLabRivalGrampsIsntAroundText',
    'rival_ready': ('_OaksLabRivalGoAheadAndChooseText', '_OaksLabRivalIllGetABetterPokemonThanYou'),
    'rival_after': '_OaksLabRivalMyPokemonLooksStrongerText',
    'offer': '_OaksLabOakChooseMonText',
    'choose': ('_OaksLabOak1WhichPokemonDoYouWantText', '_OaksLabOak1GoAheadItsYours'),
    'advice': '_OaksLabOak1YourPokemonCanFightText',
    'look': ('_OaksLabThoseArePokeBallsText', '_OaksLabThatsAPokeball'),
    'received': ('_OaksLabReceivedMonText', '_OaksLabReceivedText'),
    'challenge': '_OaksLabRivalIllTakeYouOnText',
    'farewell': '_OaksLabRivalSmellYouLaterText',
    'pokedex_got': '_OaksLabOak1HowIsYourPokedexComingText',
    'raise': ('_OaksLabOak1RaiseYourYoungPokemonText', '_OaksLabOak1YouShouldTalkToIt'),
    'deliver': '_OaksLabOak1DeliverParcelText',
    'thanks': '_OaksLabOak1ParcelThanksText',
    'gramps': '_OaksLabRivalGrampsText',
    'rival_second': ('_OaksLabRivalWhatDidYouCallMeForText', '_OaksLabRivalMyPokemonHasGrownStrongerText'),
    'request': '_OaksLabOakIHaveARequestText',
    'invention': '_OaksLabOakMyInventionPokedexText',
    'got_pokedex': '_OaksLabOakGotPokedexText',
    'dream': '_OaksLabOakThatWasMyDreamText',
    'rival_leave': '_OaksLabRivalLeaveItAllToMeText',
    'mart_hello': '_ViridianMartClerkYouCameFromPalletTownText',
    'mart_parcel': '_ViridianMartClerkParcelQuestText',
    'mart_bye': '_ViridianMartClerkSayHiToOakText',
    'r22_before': '_Route22RivalBeforeBattleText1',
    'r22_after': '_Route22RivalAfterBattleText1',
    'around': '_OaksLabOak1PokemonAroundTheWorldText',
    'poke_balls': '_OaksLabOak1ReceivedPokeballsText',
    'balls_how': '_OaksLabGivePokeballsExplanationText',
    'see_me': '_OaksLabOak1ComeSeeMeSometimesText',
    'sleepy': '_ViridianCityOldManSleepyPrivatePropertyText',
    'coffee': ('_ViridianCityOldManHadMyCoffeeNowText', '_ViridianCityOldManHadMyCoffeeNowText'),
    # Red and Blue only; Yellow points at spare Yellow texts, never read there.
    'catch_how': ('_ViridianCityOldManKnowHowToCatchPokemonText', '_OaksLabPikachuDislikesPokeballsText1'),
    'time_money': ('_ViridianCityOldManTimeIsMoneyText', '_OaksLabPikachuDislikesPokeballsText2'),
    'weaken': ('_ViridianCityOldManYouNeedToWeakenTheTargetText', '_ViridianCityOldManYouNeedToWeakenTheTargetText'),
    # Yellow-only lines; Red and Blue point at unrelated spare texts, never read there.
    'want_again': ('_Route22RivalBeforeBattleText2', '_ViridianCityOldManWantMeToShowYouAgainText'),
    'watch_closely': ('_Route22RivalAfterBattleText2', '_ViridianCityOldManWatchCloselyText'),
    'not_good': ('_ViridianCityGambler1GymAlwaysClosedText', '_ViridianCityOldManNotGoodEnoughForYouText'),
    'losing_touch': ('_ViridianCityGambler1GymLeaderReturnedText', '_ViridianCityOldManLosingMyTouchText'),
    'old_man': ('ViridianCityOldManText', 'ViridianCityOldMan2Text'),
    'old_man_again': ('ViridianCityOldManText', 'ViridianCityOldManText'),
    'guard_deny': 'Route23YouDontHaveTheBadgeYetText',
    'guard_ok': 'Route23OhThatIsTheBadgeText',
    'guard_rows': 'Route23GuardsYCoords',
    'badge_list': 'BadgeTextPointers',
    'champion_intro': '_ChampionsRoomRivalIntroText',
    'champion_after': '_ChampionsRoomRivalAfterBattleText',
    'names': 'MonsterNames',
    'dex_order': 'PokedexOrder',
    'question': 'ViridianCityYoungster2Text',
    'cook': 'SSAnneKitchenCook7Text',
    'meal': '_SSAnneKitchenCook7MainCourseIsText',
    'dish': 'SSAnneKitchenCook7SalmonDuSaladText',
    'ask': '_ViridianCityYoungster2YouWantToKnowAboutText',
    'yes': 'ViridianCityYoungster2CaterpieAndWeedleDescriptionText',
    'no': 'ViridianCityYoungster2OkThenText',
}

# Opening branches for people who have more than one response. No battle
# result, item receipt or late-story lines in place of an introduction.
GREETINGS = {
    'BluesHouseDaisySitting': 'BluesHouseDaisyRivalAtLab',
    'Route1Youngster1': 'Route1Youngster1MartSample',
    'ViridianCityGambler1': 'ViridianCityGambler1GymAlwaysClosed',
    'ViridianCityGirl': 'ViridianCityGirlHasntHadHisCoffeeYet',
    'ViridianCityOldManSleepy': 'ViridianCityOldManSleepyPrivateProperty',
    'ViridianCityFisher': 'ViridianCityFisherYouCanHaveThis',
    'ViridianCityOldMan': 'ViridianCityOldManHadMyCoffeeNow',
    'ViridianCityOldMan2': 'ViridianCityOldManHadMyCoffeeNow',
    'ViridianGymGymGuide': 'ViridianGymGuidePreBattle',
    'PewterCitySuperNerd1': 'PewterCitySuperNerd1DidYouCheckOutMuseum',
    'PewterCitySuperNerd2': 'PewterCitySuperNerd2DoYouKnowWhatImDoing',
    'PewterCityYoungster': 'PewterCityYoungsterGoTakeOnBrock',
    'PewterGymGuide': 'PewterGymGuidePreAdvice',
    'Museum1FScientist1': 'Museum1FScientist1WouldYouLikeToComeIn',
    'Museum1FScientist2': 'Museum1FScientist2TakeThisToAPokemonLab',
    'Route22GateGuard': 'Route22GateGuardNoBoulderbadge',
    'CeruleanTrashedHouseFishingGuru': 'CeruleanTrashedHouseFishingGuruTheyStoleATM',
    'BikeShopClerk': 'BikeShopClerkWelcome',
    'BikeShopYoungster': 'BikeShopYoungsterTheseBikesAreExpensive',
    'BillsHouseBillPokemon': 'BillsHouseBillImNotAPokemon',
    'BillsHouseBillSSTicket': 'BillsHouseBillThankYou',
    'VermilionCityGambler1': 'VermilionCityGambler1DidYouSee',
    'VermilionCitySailor1': 'VermilionCitySailor1WelcomeToSSAnne',
    'MtMoonPokecenterMagikarpSalesman': 'MtMoonPokecenterMagikarpSalesmanIGotADeal',
    'MtMoonB2FSuperNerd': 'MtMoonB2FSuperNerdTheyreBothMine',
    'NameRatersHouseNameRater': 'NameRatersHouseNameRaterWantMeToRate',
    'LavenderTownLittleGirl': 'LavenderTownLittleGirlDoYouBelieveInGhosts',
    'LavenderCuboneHouseBrunetteGirl': 'LavenderCuboneHouseBrunetteGirlPoorCubonesMother',
    'LavenderMartCooltrainerM': 'LavenderMartCooltrainerMRevive',
    'MrFujisHouseSuperNerd': 'MrFujisHouseSuperNerdMrFujiIsntHere',
    'MrFujisHouseLittleGirl': 'MrFujisHouseLittleGirlThisIsMrFujisHouse',
    'PokemonTower2FRival': 'PokemonTower2FRivalWhatBringsYouHere',
    'PokemonTower7FMrFuji': 'PokemonTower7FMrFujiRescue',
    'SaffronGymGymGuide': 'SaffronGymGuideChampInMaking',
    'SilphCo2FSilphWorkerF': 'SilphCo2FSilphWorkerFPleaseTakeThis',
    'SilphCo3FSilphWorkerM': 'SilphCo3FSilphWorkerMWhatShouldIDo',
    'SilphCo4FSilphWorkerM': 'SilphCo4FSilphWorkerMImHiding',
    'SilphCo5FSilphWorkerM': 'SilphCo5FSilphWorkerMThatsYouRight',
    'SilphCo6FSilphWorkerM1': 'SilphCo6FSilphWorkerM1TookOverTheBuilding',
    'SilphCo6FSilphWorkerF1': 'SilphCo6FSilphWorkerF1SuchACoward',
    'SilphCo6FSilphWorkerF2': 'SilphCo6FSilphWorkerF2TeamRocketConquerWorld',
    'SilphCo6FSilphWorkerM3': 'SilphCo6FSilphWorkerM3TargetedSilph',
    'SilphCo7FSilphWorkerM1': 'SilphCo7FSilphWorkerM1IsOurPresidentOk',
    'SilphCo7FSilphWorkerM2': 'SilphCo7FSilphWorkerM2AfterTheMasterBall',
    'SilphCo7FSilphWorkerM3': 'SilphCo7FSilphWorkerM3ItWouldBeBad',
    'SilphCo7FSilphWorkerM4': 'SilphCo7FSilphWorkerM4ItsReallyDangerousHere',
    'SilphCo8FSilphWorkerM': 'SilphCo8FSilphWorkerMSilphIsFinished',
    'SilphCo10FSilphWorkerF': 'SilphCo10FSilphWorkerFImScared',
    'SilphCo6FSilphWorkerM2': 'SilphCo6FSilphWorkerMHelpMePlease',
    'SilphCo9FNurse': 'SilphCo9FNurseYouLookTired',
    'SSAnneCaptainsRoomCaptain': 'SSAnneCaptainsRoomRubCaptainsBack',
    'MrFujisHouseMrFuji': 'MrFujisHouseMrFujiIThinkThisMayHelpYourQuest',
    'MrPsychicsHouseMrPsychic': 'MrPsychicsHouseMrPsychicYouWantedThis',
    'CeladonMart3FClerk': 'CeladonMart3FClerkTM18PreReceive',
    'CeladonMartRoofLittleGirl': 'CeladonMartRoofLittleGirlImThirsty',
    'CeladonDinerGymGuide': 'CeladonDinerGymGuideImFlatOutBusted',
    'Route12Gate2FBrunetteGirl': 'Route12Gate2FBrunetteGirlYouCanHaveThis',
    'CopycatsHouse2FCopycat': 'CopycatsHouse2FCopycatDoYouLikePokemon',
    'CopycatsHouse2FPC': 'CopycatsHouse2FPCMySecrets',
    'CeruleanCitySlowbro': 'CeruleanCitySlowbroTookASnooze',
    'CeruleanCityElectrode': 'CeruleanCityElectrodeTookASnooze',
    'FuchsiaCityFossilSign': 'FuchsiaCityFossilSignUndetermined',
    'RocketHideoutB3FRocket2': 'RocketHideout3Battle',
    'Route16Biker4': 'Route16biker4Battle',
    'SilphCo11FRocket': 'SilphCo11FRocket2Battle',
    'Route24CooltrainerM1': 'Route24CooltrainerM1YouBeatOurContest',
    'SafariZoneSecretHouseFishingGuru': 'SafariZoneSecretHouseFishingGuruYouHaveWon',
    'GameCornerRocket': 'GameCornerRocketImGuardingThisPoster',
    'RocketHideoutB4FGiovanni': 'RocketHideoutB4FGiovanniImpressedYouGotHere',
    'WardensHouseWarden': 'WardensHouseWardenGibberish1',
    'Route16Gate1FGuard': 'Route16Gate1FGuardNoPedestriansAllowed',
    'Route18Gate1FGuard': 'Route18Gate1FGuardYouNeedABicycle',
    'BrunosRoomBruno': 'BrunoBeforeBattle',
    'AgathasRoomAgatha': 'AgathaBeforeBattle',
}


def openings(sym):
    # Use the file offset as a key so that fixed-bank pointers work regardless
    # of the bank of the map that references them.
    def offset(label):
        bank, addr = sym[label]
        return addr if addr < 0x4000 else bank * 0x4000 + addr - 0x4000

    out = {}
    maps = tuple(s.removesuffix('_TextPointers') for s in sym if s.endswith('_TextPointers'))
    addresses = sorted(set(sym.values()))
    lengths = {a: b[1] - a[1] for a, b in zip(addresses, addresses[1:]) if a[0] == b[0]}
    for label, at in sym.items():
        if not label.startswith(maps) or not label.endswith('Text') or at[0] >= 0x20:
            continue
        if '.' in label or '_' in label or 'BattleText' in label:
            continue
        # Five-byte text_far and text_end sequences already decode normally.
        if lengths.get(at) == 5:
            continue
        stem = label[:-4]
        if stem in GREETINGS:
            target = '_' + GREETINGS[stem] + 'Text'
            if target not in sym:
                target = target[1:]  # Some message bodies have no leading underscore.
            assert sym[target][0] >= 0x20, target
        elif stem.endswith(('PokecenterNurse', 'LobbyNurse')):
            target = '_PokemonCenterWelcomeText'
        elif stem.endswith(('PokecenterLinkReceptionist', 'LobbyLinkReceptionist')):
            target = '_CableClubNPCAreaReservedFor2FriendsLinkedByCableText'
        elif stem.endswith(('PokecenterChansey', 'LobbyChansey')):
            target = '_NurseChanseyText'
        elif stem.startswith('Route23Guard') or stem.startswith('Route23Swimmer'):
            target = '_Route23YouDontHaveTheBadgeYetText'
        elif stem.endswith('OaksAide'):
            target = '_OaksAideHiText'
        elif at[0] == 0 and 'Clerk' in stem:
            target = '_PokemartGreetingText'
        else:
            target = next(('_' + stem + s + 'Text' for s in
                           ('', 'Battle', 'PreBattle', 'BeforeBattle', 'ChampInMaking',
                            'Intro', 'DoYouLikeToFish', 'Normal', 'FirstTimeHere',
                            'DoYouNeedSomeGameCoins', 'ThrowingMeOff', 'WantSomeCoins',
                            'WantToPlay', 'SlowbroUseSonicboom', 'ElectrodeUseSonicboom')
                           if '_' + stem + s + 'Text' in sym), None)
        if target:
            out[offset(label)] = offset(target)
    for src, target in {
        'MtMoonB2FJessieJames': '_MtMoonJessieJamesText1',
        'RocketHideoutB4FJessieJames': '_RocketHideoutJessieJamesText1',
        'PokemonTower7FJessieJames': '_PokemonTowerJessieJamesText1',
        'SilphCo11FJessieJames': '_SilphCoJessieJamesText1',
        'Route24CooltrainerM4': '_Route24DamianText1',
        'ViridianPokeCenterChansey': '_NurseChanseyText',
        'Route3SuperNerd': '_Route3Text1', 'PewterPokecenterCooltrainerF': '_PewterPokecenterText3',
        'VermilionCityOfficerJenny': '_OfficerJennyText1', 'CeruleanMelaniesHouseMelanie': '_MelanieText1',
        'Route22Rival1': '_Route22RivalBeforeBattleText1', 'Route22Rival2': '_Route22RivalBeforeBattleText2',
        'CeladonMansion1FGranny': '_CeladonMansion1Text2', 'Museum2FHiker': '_Museum2FHikerText1',
    }.items():
        if src + 'Text' in sym and target in sym:
            out[offset(src + 'Text')] = offset(target)
    # Two gyms number their greetings rather than naming them for each speaker.
    for gym, first, actors in [('CeruleanGym', 1, ['CooltrainerF', 'Swimmer']),
                               ('CeladonGym', 2, ['CooltrainerF1', 'Beauty1', 'CooltrainerF2',
                                                  'Beauty2', 'CooltrainerF3', 'Beauty3', 'CooltrainerF4'])]:
        for i, actor in enumerate(actors, first):
            out[offset(gym + actor + 'Text')] = offset(f'_{gym}BattleText{i}')
    assert all(0x80000 <= body < 0x100000 for body in out.values())
    return out


def pointer(sym, key):
    bank, addr = sym[key]
    return f'FarPtr::new(0x{bank:02x}, 0x{addr:04x})'


def intro(sym, yellow):
    fields = {k: pointer(sym, v[int(yellow)] if isinstance(v, tuple) else v) for k, v in INTRO.items()}
    balls = [('Eevee', 25)] if yellow else [('Bulbasaur', 1), ('Charmander', 4), ('Squirtle', 7)]
    offers = []
    for name, dex in balls:
        obj = pointer(sym, f'OaksLab{name}PokeBallText')
        ask = fields['look'] if yellow else pointer(sym, f'_OaksLabYouWant{name}Text')
        offers.append(f'({obj}, {ask}, {dex})')
    fields['balls'] = '&[\n        ' + ',\n        '.join(offers) + ',\n    ]'
    if yellow:
        parts = [f'_OaksLabRivalTakesText{i}' for i in range(1, 6)] + ['_OaksLabOakGivesText']
    else:
        parts = ['_OaksLabMonEnergeticText']
    fields['handoff'] = '&[' + ', '.join(pointer(sym, n) for n in parts) + ']'
    fields['last_ball'] = fields['look'] if yellow else pointer(sym, '_OaksLabLastMonText')
    return fields


def generate(red, blue, yellow):
    assert intro(red, False) == intro(blue, False)
    lines = ['// @generated by tools/gen_gen1_dialogue.py. Cartridge addresses only, no dialogue.',
             'use crate::rom::FarPtr;', '', 'pub(super) struct Intro {']
    for key in INTRO:
        lines.append(f'    pub {key}: FarPtr,')
    lines.extend(['    pub balls: &\'static [(FarPtr, FarPtr, u8)],',
                  '    pub handoff: &\'static [FarPtr],', '    pub last_ball: FarPtr,', '}'])
    for version, sym in [('RB', red), ('Y', yellow)]:
        lines += ['', f'pub(super) static {version}: Intro = Intro {{']
        for key, value in intro(sym, version == 'Y').items():
            lines.append(f'    {key}: {value},')
        lines.append('};')
    r, b, y = map(openings, [red, blue, yellow])
    common = {k: v for k, v in r.items() if b.get(k) == v}
    for version, table in [('SHARED', common), ('RED', r), ('BLUE', b), ('YELLOW', y)]:
        lines += ['', f'pub(super) static {version}: &[(usize, usize)] = &[']
        rows = [f'(0x{k:05x}, 0x{v:05x}),' for k, v in sorted(table.items())
                if version not in ('RED', 'BLUE') or k not in common]
        for i in range(0, len(rows), 4):
            lines.append('    ' + ' '.join(rows[i:i + 4]))
        lines.append('];')
    dest = Path(__file__).resolve().parents[1] / 'crates/retold-core/src/gen1/game/messages.rs'
    dest.write_text('\n'.join(lines) + '\n')
    print('Indexed opening messages:', len(r), len(b), len(y))


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    rb, y = map(Path, sys.argv[1:])
    generate(read_sym(rb / 'pokered.sym'), read_sym(rb / 'pokeblue.sym'), read_sym(y / 'pokeyellow.sym'))

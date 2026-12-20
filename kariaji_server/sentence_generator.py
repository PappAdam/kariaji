from pathlib import Path
import random

ROOT_DIR = Path(__file__).resolve().parent.parent


def load_lines(filename: str, skip_header: bool = False) -> list[str]:
    path = ROOT_DIR / filename
    with path.open("r", encoding="utf-8") as f:
        lines = [line.strip() for line in f if line.strip()]
    return lines[1:] if skip_header else lines


# --- 1. ÖSSZES MAGYAR SZÓFAJ BETÖLTÉSE ---

fonevek = [w for w in load_lines("fonev.txt") if len(w) > 1]
melleknevek = load_lines("melleknev.txt")
hatarozok = load_lines("hatarozo.txt")
igek = load_lines("ige.txt")
igekotok = load_lines("igekoto.txt")
ikerszok = [w for w in load_lines("ikerszo.txt") if "-" in w]
indulatszok = load_lines("indulatszo.txt")
kotoszok = load_lines("kotoszo.txt")
nevelo_tagadoszok = load_lines("nevelo_tagadoszo.txt")
nevmasok = load_lines("nevmas.txt")
nevutok = load_lines("nevuto.txt")
roviditesek = load_lines("rovidites.txt")
szamnevek = load_lines("szamnev.txt")

# Szófaji alcsoportok: rövid, természetes szavak előnyben részesítése,
# a hosszú zárt osztályú szavak (sohasem, különben, stb.) ritkítása
hatarozott_nevelok = [w for w in nevelo_tagadoszok if w in {"a", "az"}] or ["a", "az"]
hatarozatlan_nevelok = [w for w in nevelo_tagadoszok if w == "egy"] or ["egy"]
mennyisegi_nevelok = [w for w in nevelo_tagadoszok if w in {"csupa", "mind"}]
tiltoszok = [w for w in nevelo_tagadoszok if w == "ne"]
ritka_tagadoszok = [
    w for w in nevelo_tagadoszok if w in {"sohase", "sohasem", "sose", "sosem"}
] + (["soha nem"] if "soha" in nevelo_tagadoszok else [])
kijelento_tagadoszok = ["nem"] * 40 + ritka_tagadoszok
hiany_tagadoszok = [
    w for w in nevelo_tagadoszok if w in {"sosincs", "úgysincs", "úgysincsen"}
]

alany_nevmasok = [
    w for w in nevmasok
    if w in {
        "valaki", "mindenki", "senki", "akárki", "bárki",
        "valami", "semmi", "egyik", "másik",
    }
] or nevmasok
mutato_nevmasok = (
    [w for w in nevmasok if w in {"ez", "az"}] * 20
    + [w for w in nevmasok if w in {"emez", "amaz", "ugyanez", "ugyanaz"}]
)
jelzo_nevmasok = [
    w for w in nevmasok
    if w in {"ilyen", "olyan", "valamilyen", "efféle", "afféle", "sokféle", "többféle"}
]
hatarozo_nevmasok = [
    w for w in nevmasok
    if w in {"vele", "nála", "benne", "rajta", "alatta", "felette", "előtte", "utána"}
]

rovid_nevutok = [
    w for w in nevutok
    if w in {"alatt", "előtt", "után", "közt", "felé", "felől", "alól", "ellen"}
]
ritka_nevutok = [
    w for w in nevutok
    if w in {
        "felett", "fölött", "mellett", "mögött", "között", "körül", "mögül",
        "miatt", "nélkül", "szerint", "számára", "részére", "iránt",
        "helyett", "végett", "folyamán", "során", "útján",
    }
]
alany_nevutok = (rovid_nevutok * 12 + ritka_nevutok) or nevutok

tove_szamnevek = (
    [w for w in szamnevek if w in {"két", "három", "négy", "öt", "hat", "hét", "nyolc", "kilenc", "tíz", "sok"}] * 25
    + [
        w for w in szamnevek
        if not w.endswith((".", "i", "féle", "szor", "szer", "ször"))
        and w not in {"csakannyi"}
    ]
) or szamnevek
szorzo_szamnevek = [
    w for w in szamnevek if w.endswith(("szor", "szer", "ször"))
]
mennyiseg_roviditesek = [w for w in roviditesek if w in {"kb.", "max.", "min."}]
pelda_roviditesek = [w for w in roviditesek if w in {"pl.", "ill."}]
zaro_roviditesek = [w for w in roviditesek if w in {"stb", "etc."}]
mertekegyseg_roviditesek = [w for w in roviditesek if w in {"db", "kg", "km", "cm", "dl"}]

hatarozo_ikerszok = [
    w for w in ikerszok
    if w in {
        "alig-alig", "egyre-másra", "hébe-hóba", "imitt-amott",
        "innen-onnan", "itt-ott", "jól-rosszul", "néha-néha",
        "olykor-olykor", "pikk-pakk", "reggel-este", "réges-rég",
        "télen-nyáron", "így-úgy",
    }
] or ikerszok

nem_vesszos_kotoszok = {"és", "s", "meg", "vagy"}
gyakori_kotoszok = [w for w in kotoszok if w in {"és", "de", "mert", "vagy", "meg", "s"}]
ritka_kotoszok = [
    w for w in kotoszok
    if w in {"viszont", "pedig", "tehát", "ezért", "azért", "ugyanis", "hiszen", "különben", "bár"}
]
tagmondat_kotoszok = (gyakori_kotoszok * 35 + ritka_kotoszok) or kotoszok

# --- 2. HANGREND ÉS RAGOZÁS SEGÉDFÜGGVÉNYEK ---

MELY_MGH = set("aáoóuú")
MAGAS_MGH = set("eéiíöőüű")
MGH = MELY_MGH | MAGAS_MGH


def hangrend(szo: str) -> str:
    """Eldönti, hogy mély vagy magas ragot kapjon a szó."""
    van_mely = any(c in MELY_MGH for c in szo.lower())
    van_magas = any(c in MAGAS_MGH for c in szo.lower())
    if van_mely and not van_magas:
        return "mely"
    if van_magas and not van_mely:
        return "magas"
    for c in reversed(szo.lower()):
        if c in MELY_MGH:
            return "mely"
        if c in MAGAS_MGH:
            return "magas"
    return "mely"


def nevelo(szo: str) -> str:
    """Kiválasztja a megfelelő határozott névelőt (a / az) a névelő listából."""
    if not szo:
        return hatarozott_nevelok[0]
    return "az" if szo[0].lower() in MGH else "a"


def ragoz_targy(fonev: str) -> str:
    """Főnévből tárgyesetet képez (-t, -at, -et, -ot, -öt)."""
    utolso = fonev[-1].lower()
    if utolso == "a":
        return fonev[:-1] + "át"
    if utolso == "e":
        return fonev[:-1] + "ét"
    if utolso in MGH:
        return fonev + "t"

    if utolso in "jlnrsz":
        return fonev + ("ot" if hangrend(fonev) == "mely" else "et")
    return fonev + ("at" if hangrend(fonev) == "mely" else "et")


def ragoz_hely(fonev: str) -> str:
    """Helyhatározót képez (-ban / -ben)."""
    rag = "ban" if hangrend(fonev) == "mely" else "ben"
    if fonev[-1].lower() == "a":
        return fonev[:-1] + "á" + rag
    if fonev[-1].lower() == "e":
        return fonev[:-1] + "é" + rag
    return fonev + rag


def ragoz_eszkoz(fonev: str) -> str:
    """Eszközhatározót képez (-val / -vel) teljes hasonulással."""
    hr = hangrend(fonev)
    al_el = "al" if hr == "mely" else "el"
    lower = fonev.lower()
    utolso = lower[-1]

    if utolso == "a":
        return fonev[:-1] + "ával"
    if utolso == "e":
        return fonev[:-1] + "ével"
    if utolso in MGH:
        return fonev + ("val" if hr == "mely" else "vel")

    if lower.endswith("dzs"):
        return fonev[:-3] + "ddzs" + al_el
    for digraf in ("cs", "dz", "gy", "ly", "ny", "sz", "ty", "zs"):
        if lower.endswith(digraf):
            return fonev[:-2] + fonev[-2] + fonev[-2:] + al_el

    if len(lower) >= 2 and lower[-1] == lower[-2]:
        return fonev + al_el
    return fonev + fonev[-1] + al_el


def ragoz_ige_e3(ige: str, hatarozott_targy: bool = False) -> str:
    """Egyes szám 3. személyű jelen idejű ragozás (alanyi vs tárgyas)."""
    if not hatarozott_targy:
        return ige

    to = ige[:-2] if ige.lower().endswith("ik") and len(ige) > 3 else ige
    hr = hangrend(to)
    if hr == "magas":
        return to + "i"

    if to.lower().endswith("sz"):
        return to[:-2] + "ssza"
    if to.lower().endswith("dz"):
        return to[:-2] + "ddza"
    if to.lower().endswith(("s", "z")):
        return to + to[-1] + "a"

    return to + "ja"


# --- 3. MONDATÉPÍTŐ SEGÉDFÜGGVÉNYEK MINDEN SZÓFAJHOZ ---

def valaszt_fonev() -> str:
    return random.choice(fonevek)


def valaszt_melleknev() -> str:
    return random.choice(melleknevek)


def valaszt_ige() -> str:
    return random.choice(igek)


def valaszt_hatarozo() -> str:
    return random.choice(hatarozok)


def fonevi_szerkezet(
    fonev: str,
    *,
    targyeset: bool = False,
    hatarozott: bool = True,
    hasznal_szamnevet: bool = False,
    hasznal_jelzot: bool = True,
    hasznal_nevmas_jelzot: bool = False,
    hasznal_roviditest: bool = False,
    osszetett_fonev: bool = False,
) -> str:
    """Névelőből, számnévből, névmásból, melléknévből, rövidítésből és főnévből álló szerkezet."""
    mag_fonev = ragoz_targy(fonev) if targyeset else fonev
    elemek: list[str] = []

    if hasznal_jelzot:
        elemek.append(valaszt_melleknev())

    elemek.append(mag_fonev)

    if hasznal_szamnevet and tove_szamnevek:
        szam = random.choice(tove_szamnevek)
        szam_resz: list[str] = []
        if hasznal_roviditest and mennyiseg_roviditesek:
            szam_resz.append(random.choice(mennyiseg_roviditesek))
        szam_resz.append(szam)
        if hasznal_roviditest and mertekegyseg_roviditesek and random.random() < 0.2:
            szam_resz.append(random.choice(mertekegyseg_roviditesek))
        elemek = szam_resz + elemek
    elif hasznal_nevmas_jelzot and jelzo_nevmasok:
        elemek = [random.choice(jelzo_nevmasok)] + elemek

    if hatarozott:
        if mutato_nevmasok and random.random() < 0.02:
            mutato = random.choice(mutato_nevmasok)
            alap = f"{mutato} {nevelo(elemek[0])} {' '.join(elemek)}"
        else:
            alap = f"{nevelo(elemek[0])} {' '.join(elemek)}"
    elif hasznal_szamnevet and elemek[0] == "egy":
        alap = " ".join(elemek)
    elif hasznal_roviditest and pelda_roviditesek and random.random() < 0.08:
        alap = f"{random.choice(pelda_roviditesek)} {random.choice(hatarozatlan_nevelok)} {' '.join(elemek)}"
    else:
        alap = f"{random.choice(hatarozatlan_nevelok)} {' '.join(elemek)}"

    if osszetett_fonev:
        masik = valaszt_fonev()
        masik_rag = ragoz_targy(masik) if targyeset else masik
        masik_nevelo = nevelo(masik_rag) if hatarozott else random.choice(hatarozatlan_nevelok)
        return f"{alap} és {masik_nevelo} {masik_rag}"

    return alap


def alany_szerkezet() -> str:
    """Alanyt képez szinte mindig főnevekből, csak elvétve névmásból."""
    if mennyisegi_nevelok and random.random() < 0.008:
        szam_alany = random.choice(mennyisegi_nevelok)
        if szam_alany == "csupa":
            return f"csupa {valaszt_melleknev()} {valaszt_fonev()}"
        alany = valaszt_fonev()
        return f"mind {nevelo(alany)} {alany}"

    if alany_nevmasok and random.random() < 0.02:
        return random.choice(alany_nevmasok)

    alany = valaszt_fonev()
    if jelzo_nevmasok and random.random() < 0.015:
        return fonevi_szerkezet(
            alany,
            hatarozott=True,
            hasznal_jelzot=random.random() < 0.4,
            hasznal_nevmas_jelzot=True,
        )

    return fonevi_szerkezet(
        alany,
        hatarozott=True,
        hasznal_szamnevet=random.random() < 0.05,
        hasznal_jelzot=random.random() < 0.35,
        hasznal_roviditest=random.random() < 0.02,
        osszetett_fonev=random.random() < 0.35,
    )


def hely_vagy_nevutos_szerkezet() -> str:
    """Helyhatározót vagy névutós főnévi szerkezetet épít."""
    valasztas = random.random()
    if hatarozo_nevmasok and valasztas < 0.01:
        return random.choice(hatarozo_nevmasok)

    hely = valaszt_fonev()
    if alany_nevutok and valasztas < 0.22:
        nevuto = random.choice(alany_nevutok)
        fn = fonevi_szerkezet(hely, hatarozott=True, hasznal_jelzot=random.random() < 0.25)
        return f"{fn} {nevuto}"

    ragozott = ragoz_hely(hely)
    return f"{nevelo(ragozott)} {ragozott}"


def eszkoz_fonev_szerkezet() -> str:
    """Eszközhatározós főnévi szerkezetet épít (-val / -vel)."""
    fn = valaszt_fonev()
    ragozott = ragoz_eszkoz(fn)
    if random.random() < 0.25:
        jelzo = valaszt_melleknev()
        return f"{nevelo(jelzo)} {jelzo} {ragozott}"
    return f"{nevelo(ragozott)} {ragozott}"


def ige_szerkezet(
    hatarozott_targy: bool,
    negalt: bool = False,
    tiltott: bool = False,
) -> str:
    """Igéből, igekötőből és nagyon ritka tagadó-/tiltószóból képez állítmányt."""
    ige = valaszt_ige()
    ragozott = ragoz_ige_e3(ige, hatarozott_targy=hatarozott_targy)
    hasznal_igekotot = bool(igekotok) and random.random() < 0.4
    igekoto = random.choice(igekotok) if hasznal_igekotot else None

    if tiltott and tiltoszok:
        tilto = random.choice(tiltoszok)
        return f"{tilto} {ragozott} {igekoto}" if igekoto else f"{tilto} {ragozott}"

    if negalt and kijelento_tagadoszok:
        tagado = random.choice(kijelento_tagadoszok)
        if igekoto:
            return f"{tagado} {ragozott} {igekoto}"
        return f"{tagado} {ragozott}"

    if igekoto:
        return f"{igekoto}{ragozott}"
    return ragozott


def modositok_kivalasztasa() -> list[str]:
    """Elsősorban főnévi bővítményt (eszköz/hely), ritkábban határozószót ad vissza."""
    valasztas = random.random()
    if valasztas < 0.55:
        return [eszkoz_fonev_szerkezet()]
    if valasztas < 0.80:
        return [hely_vagy_nevutos_szerkezet()]
    if valasztas < 0.82 and hatarozo_ikerszok:
        return [random.choice(hatarozo_ikerszok)]
    if valasztas < 0.83 and szorzo_szamnevek:
        return [random.choice(szorzo_szamnevek)]
    return [valaszt_hatarozo()]


def _tagmondat(tagok_szama: int, kotelezo_szo: str | None = None) -> str:
    """Egy egyszerű vagy bővített tagmondatot épít fel, főnevekre helyezve a hangsúlyt."""
    kotelezo = kotelezo_szo.strip() if kotelezo_szo else ""

    if tagok_szama <= 1:
        if kotelezo:
            return f"{nevelo(kotelezo)} {kotelezo}"
        valasztas = random.random()
        if valasztas < 0.70:
            fn = valaszt_fonev()
            return f"{nevelo(fn)} {fn}"
        if indulatszok and valasztas < 0.72:
            return random.choice(indulatszok)
        if hiany_tagadoszok and valasztas < 0.73:
            return f"{random.choice(hiany_tagadoszok)} {valaszt_fonev()}"
        if tiltoszok and valasztas < 0.75:
            return ige_szerkezet(hatarozott_targy=False, tiltott=True)
        return ige_szerkezet(hatarozott_targy=False, negalt=random.random() < 0.02)

    if kotelezo and (tagok_szama < 5 or random.random() < 0.6):
        alany_szoveg = fonevi_szerkezet(
            kotelezo,
            hatarozott=True,
            hasznal_jelzot=random.random() < 0.35,
            osszetett_fonev=random.random() < 0.25,
        )
        kotelezo_felhasznalva = True
    else:
        alany_szoveg = alany_szerkezet()
        kotelezo_felhasznalva = False

    if tagok_szama == 2:
        ige_szoveg = ige_szerkezet(hatarozott_targy=False, negalt=random.random() < 0.02)
        return f"{alany_szoveg} {ige_szoveg}"

    if tagok_szama == 3:
        targy = valaszt_fonev()
        targy_szoveg = fonevi_szerkezet(
            targy,
            targyeset=True,
            hatarozott=False,
            hasznal_szamnevet=random.random() < 0.05,
            hasznal_jelzot=random.random() < 0.3,
            hasznal_roviditest=random.random() < 0.02,
            osszetett_fonev=random.random() < 0.3,
        )
        ige_szoveg = ige_szerkezet(hatarozott_targy=False, negalt=random.random() < 0.02)
        return f"{alany_szoveg} {ige_szoveg} {targy_szoveg}"

    if tagok_szama == 4:
        targy = valaszt_fonev()
        targy_szoveg = fonevi_szerkezet(
            targy,
            targyeset=True,
            hatarozott=True,
            hasznal_szamnevet=random.random() < 0.04,
            hasznal_jelzot=random.random() < 0.35,
            osszetett_fonev=random.random() < 0.35,
        )
        modositok = modositok_kivalasztasa()
        ige_szoveg = ige_szerkezet(hatarozott_targy=True, negalt=random.random() < 0.03)
        return f"{' '.join(modositok)} {alany_szoveg} {ige_szoveg} {targy_szoveg}"

    targy = valaszt_fonev()
    targy_szoveg = fonevi_szerkezet(
        targy,
        targyeset=True,
        hatarozott=True,
        hasznal_szamnevet=random.random() < 0.04,
        hasznal_jelzot=random.random() < 0.45,
        hasznal_nevmas_jelzot=random.random() < 0.015,
        hasznal_roviditest=random.random() < 0.02,
        osszetett_fonev=random.random() < 0.4,
    )
    modositok = modositok_kivalasztasa()
    ige_szoveg = ige_szerkezet(hatarozott_targy=True, negalt=random.random() < 0.03)
    if kotelezo and not kotelezo_felhasznalva:
        hely_szoveg = f"{nevelo(kotelezo)} {kotelezo} {random.choice(alany_nevutok)}"
    else:
        hely_szoveg = hely_vagy_nevutos_szerkezet()

    resz = f"{' '.join(modositok)} {alany_szoveg} {ige_szoveg} {targy_szoveg} {hely_szoveg}"
    if zaro_roviditesek and random.random() < 0.015:
        resz += f", {random.choice(zaro_roviditesek).rstrip('.')}."
        return resz
    return resz


def general_mondat(tagok_szama: int = 4, kotelezo_szo: str | None = None) -> str:
    """Magyar mondatot generál az összegyűjtött szófajok szabályai alapján."""
    if tagok_szama >= 6 and tagmondat_kotoszok:
        elso_szo, masodik_szo = (
            (kotelezo_szo, None) if random.random() < 0.5 else (None, kotelezo_szo)
        )
        elso = _tagmondat(4, elso_szo)
        masodik = _tagmondat(3 if tagok_szama == 6 else 5, masodik_szo)
        kotoszo = random.choice(tagmondat_kotoszok)
        elvalaszto = " " if kotoszo in nem_vesszos_kotoszok else ", "

        if indulatszok and random.random() < 0.015:
            mondat = f"{random.choice(indulatszok)}, {elso}{elvalaszto}{kotoszo} {masodik}"
        else:
            mondat = f"{elso}{elvalaszto}{kotoszo} {masodik}"
    else:
        mondat = _tagmondat(tagok_szama, kotelezo_szo)
        if tagok_szama >= 5 and indulatszok and random.random() < 0.015:
            mondat = f"{random.choice(indulatszok)}, {mondat}"

    if not mondat.endswith((".", "!", "?")):
        mondat += "!" if tiltoszok and mondat.lower().startswith("ne ") else "."

    return mondat[0].upper() + mondat[1:] if mondat else ""


if __name__ == "__main__":
    for n in range(1, 8):
        print(f"{n} tagú:", general_mondat(n))

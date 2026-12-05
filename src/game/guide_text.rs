//! The Guide's text: one entry per control, number and idea in the game. Tooltips are taken
//! from here (name on the first line, then the tip, then the key), so a control and its Guide
//! entry never disagree. Rule (AGENTS.md): any change to what the player sees or how the game
//! works updates these entries in the same change, and What's new gets a line per version.
//! Tests in guide.rs check that every control has an entry and the word limits.

pub struct Entry {
    pub key: &'static str,
    pub name: &'static str,
    /// Shown in the tooltip and at the top of the entry. At most 60 words.
    pub tip: &'static str,
    /// More explanation, only in the Guide. At most 400 words.
    pub body: &'static str,
    /// Keyboard keys, if any.
    pub keys: &'static str,
    /// Where it sits in the Guide's list.
    pub topic: Topic,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Start,
    Plant,
    Controls,
    View,
    World,
    Game,
}

impl Topic {
    pub const ALL: [Topic; 6] = [Topic::Start, Topic::Plant, Topic::Controls, Topic::View, Topic::World, Topic::Game];
    pub fn name(self) -> &'static str {
        match self {
            Topic::Start => "Start",
            Topic::Plant => "Your plant",
            Topic::Controls => "Caring for it",
            Topic::View => "Looking around",
            Topic::World => "The world",
            Topic::Game => "Game",
        }
    }
}

const fn e(key: &'static str, name: &'static str, topic: Topic, tip: &'static str, body: &'static str, keys: &'static str) -> Entry {
    Entry { key, name, tip, body, keys, topic }
}

pub const ENTRIES: &[Entry] = &[
    // Start
    e("getting_started", "Getting started", Topic::Start,
        "You are one plant in a crowded place, a woodland edge or a rainforest. Grow leaves for sugar, roots for water and nitrogen, and store enough sugar for the hard season: winter in the woodland, the dry season in the rainforest.",
        "Choose the place under Place, pick a seed, then press Play (or Space). Watch the three meters on the left: Water, Sugar and Nitrogen. When one runs low, act: close the stomata in a heat wave, favour roots when nitrogen or water is short, favour shoots when the leaves sit in shade. Wake buds in good light to branch toward the sun, and prune branches that cost more than they earn. If you would rather watch, turn on the Autopilot; it explains every choice in the log.",
        "Space plays and pauses"),
    e("choose_seed", "Seeds", Topic::Start,
        "Click a seed to choose it. Each seed's DNA gives it tendencies; what it becomes depends on them and on your choices.",
        "Three seeds are offered, each from random DNA. Your plant has no species and no fixed form: it can grow into something low and bushy, tall and leggy, or anything between. Reroll offers three new seeds. Plant puts the chosen one in the ground; the game then starts paused at the slowest speed.",
        "Enter plants the chosen seed"),
    e("preview", "Preview", Topic::Start,
        "Roughly how a seed grows in one season, alone in good weather, above and below ground. In the game, shade, dry spells, rivals and your choices change it.",
        "The three previews share one scale, so their sizes can be compared. The brown part is the soil with the roots.",
        ""),
    e("tendencies", "Tendencies", Topic::Start,
        "How a seed tends to grow, from its DNA: growth, leaves, branching, roots, thirst, wood, leaf life, shade response and leaf power.",
        "Growth: compact or leggy stems. Leaves: small or large. Branching: one leader or bushy. Roots: shoots first or roots first. Thirst: bold plants keep their stomata open longer, cautious ones close early. Wood: soft and quick or dense and strong (stronger stems hold in storms). Leaf life: short-lived leaves are cheap and replaced often, long-lived ones last. In shade: stays put or stretches toward light. Leaf power: how much sugar a leaf makes in full light.",
        ""),
    e("name", "Name", Topic::Start,
        "What your plant is called. Type to change it. Left empty, it is called Your plant.",
        "The name shows on the left panel, over your plant, and in the list of saved games.",
        ""),
    e("reroll", "Reroll", Topic::Start, "New seeds in place of the ones you did not keep.", "Tick Keep on a seed you like and Reroll leaves it where it is.", ""),
    e("keep_seed", "Keep", Topic::Start, "Keeps this seed when you Reroll. Green: kept.", "Reroll replaces only the seeds that are not kept. With all three kept, Reroll has nothing to do.", ""),
    e("plant", "Plant", Topic::Start,
        "Puts the chosen seed in the ground, in the place chosen under Place. The game starts paused at the slowest speed.",
        "Planting starts a new game with its own save. Your earlier games stay in Load.",
        "Enter"),
    e("woodland", "Woodland", Topic::Start,
        "Starts the new game at a temperate woodland edge: spring, summer, autumn and a cold winter, when plants rest. Lit: chosen.",
        "Days are long in summer and short in winter. In autumn plants set buds and fill their stores; in winter they rest. Late frosts, summer dry spells and heat waves, storms, aphids and soaking rain come with warning. The soil is a rich topsoil over subsoil, clay and deep layers. The seeds on offer stay the same when you change the place; their previews grow in its weather.",
        ""),
    e("rainforest", "Rainforest", Topic::Start,
        "Starts the new game in a tropical rainforest: warm all year, a long wet season and one dry season of about three months, when plants rest. Lit: chosen.",
        "Days are about 12 hours all year and it never freezes. The hard time is the dry season, from about day 200 of the year: rain is rare, the air is dry, and plants stop growing and rest (aestivation) until the rains return. It is warm, so resting still costs sugar. The soil is thin: most nitrogen sits in the leaf litter and humus, which rot fast in the warmth, over poor red laterite, and heavy rain washes nitrogen away. Most neighbours keep their leaves all year; some drop them in the dry season. The seeds on offer stay the same when you change the place; their previews grow in its weather.",
        ""),
    // Plant
    e("height", "Height", Topic::Plant, "How tall your plant stands, from the ground to its highest tip.", "", ""),
    e("leaves", "Leaves", Topic::Plant, "How many leaves your plant carries.", "", ""),
    e("leaf_area", "Leaf area", Topic::Plant, "The total surface of all leaves. More area catches more light.", "", ""),
    e("sugar_today", "Sugar today", Topic::Plant, "Sugar the leaves made today from light, in grams of carbon.", "", ""),
    e("upkeep", "Upkeep", Topic::Plant,
        "Sugar burned today to keep leaves, stems and roots alive.",
        "Upkeep grows with the plant. Old woody stems breathe little; leaves and fine roots cost the most. Cold days cost less, hot days more. A resting plant breathes slower, but in the warm dry season it still burns much more than in winter.",
        ""),
    e("root_mass", "Root mass", Topic::Plant,
        "The mass of fine roots. More roots take up more water and nitrogen.",
        "Roots grow from stored sugar, toward a size set by the leaves they must supply, your seed's own balance and the Roots slider. See them in Below.",
        ""),
    e("stored_sugar", "Stored sugar", Topic::Plant,
        "Sugar and starch kept in the roots. It carries the plant through nights, dry days, winter and the dry season, and pushes out new growth when the rest ends.",
        "In autumn, or as the dry season starts, the plant fills its store for the rest. If the store looks too thin, the log warns you while there is still time: in the woodland in late summer and autumn, in the rainforest in the weeks before the dry season. Pruning bare or shaded branches cuts upkeep; before a dry season, deeper roots also help.",
        ""),
    e("aestivation", "Dry-season rest", Topic::Plant,
        "In the dry season your plant rests (aestivation): it stops growing, sets resting buds and lives on its stored sugar until the rains return. Short-lived leaves are dropped; long-lived ones stay.",
        "Aestivation is the dry-season counterpart of winter dormancy. Stems and roots breathe slower, but it is warm, so the stores drain faster than in winter. A plant whose leaves live less than about 300 days drops them over the first weeks, taking back part of their sugar and nitrogen, and leafs out again near its shoot tips when the rains come. A plant with long-lived leaves keeps them: they still earn some sugar, and the stomata close as the soil dries. The rest ends when soaking rains return, not on a set day.",
        ""),
    e("nitrogen", "Nitrogen", Topic::Plant,
        "Nitrogen held in the plant, in milligrams. Leaves need it to make sugar; without it they turn yellow.",
        "Roots take nitrogen from the soil. When it runs short, favour roots.",
        ""),
    e("water_meter", "Water meter", Topic::Plant,
        "How well the roots keep up with what the leaves lose. Low: the leaves droop and the stomata close.",
        "", ""),
    e("sugar_meter", "Sugar meter", Topic::Plant,
        "Sugar in stems and roots compared to the plant's size. Low: growth slows and branches may be shed.",
        "", ""),
    e("nitrogen_meter", "Nitrogen meter", Topic::Plant,
        "Nitrogen compared to what the leaves need. Low: the leaves turn yellow and earn less.",
        "", ""),
    e("health_colours", "Reading the plant", Topic::Plant,
        "The plant itself shows how it is: drooping leaves are short of water, yellow ones short of nitrogen or old, pale ones shaded, lime ones young.",
        "Hover a leaf for its light, water, health and what it earns. Hover a node for its bud. Each species has its own leaf shape (oval, narrow, heart-shaped or lobed) and its own green.",
        ""),
    // Controls
    e("stomata", "Stomata", Topic::Controls,
        "How far the pores in the leaves open. Open: more sugar, more water lost. Closed: saves water, earns less.",
        "The stomata also close by themselves when water runs short, so you rarely need to touch them. Close them by hand before a heat wave or dry spell. Drag the bar or use the keys.",
        "[ closes, ] opens"),
    e("roots_slider", "Roots", Topic::Controls,
        "Where new growth goes. Left: shoots and leaves. Right: roots. The middle is your seed's own balance.",
        "Favour roots when water or nitrogen run short; favour shoots when the leaves are shaded. Drag the bar or use the keys.",
        "; shoots, ' roots"),
    e("buds", "Buds", Topic::Controls,
        "Click a node to wake its bud (it grows as soon as sugar allows), again to pinch it (it stays dormant), again to release it.",
        "Woken buds show gold, pinched ones dark red. Wake buds in good light to branch toward the sun.",
        "Click a node"),
    e("pruning", "Pruning", Topic::Controls,
        "Ctrl+click a node to cut it and everything above it. The buds just below the cut wake up.",
        "Prune branches that cost more sugar than they earn, long limbs before a storm, and shoots with aphids. Every cut feeds regrowth, so prune with care.",
        "Ctrl+click a node"),
    e("autopilot", "Autopilot", Topic::Controls,
        "The autopilot makes your plant's daily choices: stomata, roots or shoots, buds and pruning. Each choice and its reason goes in the log.",
        "Touching a control yourself turns it off. It stays on next time if you leave it on. It plays safe: its plants grow a little less tall than a careful player's.",
        "P"),
    // View
    e("play", "Play", Topic::View, "Starts and pauses time. Green while time runs.", "The game always starts paused.", "Space"),
    e("speed", "Speed", Topic::View,
        "How fast days pass. Speed 1 is the slowest: a day takes 4 seconds. Speed 5 takes less than half a second.",
        "Speeds: 1 = 4 s, 2 = 3 s, 3 = 2 s, 4 = 1 s, 5 = 0.4 s per day. Choosing a speed also starts time.",
        "1 to 5"),
    e("home", "Home", Topic::View,
        "Takes the view back to your plant, at the starting zoom and angle, and follows it again.",
        "F also follows your plant, but keeps your zoom and angle.",
        "Home"),
    e("camera", "Moving the view", Topic::View,
        "Q and E or right-drag rotate, the wheel zooms, WASD or middle-drag pans, F follows your plant.",
        "Plants standing between you and your own plant are hidden so they never block it.",
        "Q E, W A S D, F, wheel"),
    e("marker", "Plant marker", Topic::View,
        "A green ring and your plant's name show where it is. They fade when you zoom in close.",
        "", ""),
    e("above", "Above", Topic::View, "The plot above ground: your plant's shoot and leaves, and the plants around it.", "", "G switches Above and Below"),
    e("below", "Below", Topic::View,
        "Cuts the near half of the plot away to show the soil and your roots.",
        "The soil has four layers: in the woodland topsoil, subsoil, clay and deep soil; in the rainforest leaf litter and humus, a thin topsoil, red laterite and weathered rock. The map views colour each layer by its water or nitrogen. Your roots are cream and brown; the roots of nearby plants are grey, so you can see who competes with you for water and nitrogen. Roots are half of a plant's life: they take up water and nitrogen and hold the stored sugar.",
        "G switches Above and Below"),
    e("map_normal", "Normal", Topic::View, "The plot as it looks.", "", "Tab cycles the map views"),
    e("map_light", "Light", Topic::View, "Shows how much sunlight reaches the ground: dark purple is deep shade, yellow full sun.", "", "L"),
    e("map_water", "Water", Topic::View, "Shows how moist the soil is: brown is dry, blue wet.", "", "M"),
    e("map_nitrogen", "Nitrogen", Topic::View, "Shows how rich the soil is in nitrogen: pale is poor, deep green rich.", "", "N"),
    e("guide", "Guide", Topic::View, "Opens and closes this Guide: every control, number and idea in the game, by topic.", "It grows with the game: each new version adds and updates its entries, and What's new says what changed. On the seed screen, use F1 (H types into the name).", "F1 or H, Esc closes"),
    // World
    e("weather", "Weather events", Topic::World,
        "Dry spells, heat waves, late frosts, storms, aphids, soaking rain, and in the rainforest late and early rains. Each is forecast in the log a few days ahead, with what helps.",
        "Which events come depends on the place. Woodland: late frosts in spring; dry spells and heat waves in summer; storms, aphids and soaking rain in the warm months. Rainforest: no frost; heat waves in the dry season; Late rains make the dry season last up to about three weeks longer; Early rains can end it early; dry spells in the wet season; storms and aphids all year, soaking rain in the wet season. Damage is capped: no event kills your plant outright. How much it hurts depends on your choices: roots, stomata, stem thickness, pruning and stored sugar. Some events help: soaking rain, early rains, or a storm that topples the rival shading you.",
        ""),
    e("seasons", "Seasons", Topic::World,
        "Woodland: spring flush, summer growth, autumn storage, winter rest. Rainforest: a long wet season of growth and one dry season of rest. The date shows the season.",
        "In the woodland the plant sets buds and fills its store in autumn as the days shorten, and rests in winter. In the rainforest there is no winter: the plant grows through the wet season and rests through the dry season (see Dry season).", ""),
    e("dry_season", "Dry season", Topic::World,
        "In the rainforest, about three months a year with little rain, dry air and hotter days, from about day 200. Plants rest through it. It ends when soaking rains return.",
        "The log says when it begins and ends. In the weeks before it, the game warns if your stores look thin for it. The soil dries from the top, so deep roots reach water longest. Plants with short-lived leaves drop them, letting light through to the ground; the ground browns and fills with dry leaves. Late rains can make it last longer, early rains can end it sooner.",
        ""),
    e("rivals", "Other plants", Topic::World,
        "The plants around you follow the same rules: they compete for light, water and nitrogen, seed into gaps and die. Hover one for its details.",
        "Plants with short-lived leaves colour in autumn and stand bare in winter, or in the rainforest yellow and stand bare through the dry season, letting light through to the ground; those with long-lived leaves stay green all year. Most rainforest neighbours are evergreen. Most rainforest trees are dipterocarps, the giants of tropical Asian forests: a tall, straight, pale trunk on plank buttresses, under a broad, lumpy crown hung with lianas; young ones wear a narrower crown. About one tree kind in six is a palm; the shrubs are tree ferns. Below shows the roots of your neighbours.", ""),
    e("log", "Event log", Topic::World, "The latest things that happened, newest first: weather, forecasts, the autopilot's choices.", "", ""),
    // Game
    e("save", "Save", Topic::Game,
        "Saves this game now. It also saves by itself when you close the game and at the start of each season.",
        "Each game is one file in the saves folder next to Phloem.exe. Deleting a file there removes that game from Load.",
        "Ctrl+S"),
    e("save_as", "Save as", Topic::Game,
        "Keeps this moment as a manual save under a name you type. Manual saves are never deleted for you.",
        "The name starts as the date in the game; type over it or keep it, then Save (Enter) or Cancel (Esc). While the name box is open, keys only type. In Load, Saves lists a game's manual saves above its earlier points; playing from one starts a separate copy, and Delete (clicked twice) removes one.",
        "Ctrl+Shift+S"),
    e("gaea", "Gaea mode", Topic::Game,
        "Developer controls for testing: switch weather events, pests, rivals and seasons on or off, turn the game into a rainforest, fill water, sugar or nitrogen, run faster, call up weather, and show the light grid.",
        "Switches: Weather events, Pests, Rivals (off: they stand still), Seasons (off: the day of the year stays put), Always noon (the sun only; the simulation is not changed), Light grid (every cell holding leaves, purple for shade to yellow for sun) and Rainforest. Rainforest changes the game's place: from the next day the climate, events and how the soil weathers are the rainforest's, and the world is drawn with the rainforest art; the plants and soil layers already there stay. Off turns it back into the woodland. Green means on. Your plant: Fill water, Fill sugar (enough for the coming winter or dry season), Fill nitrogen. Faster speeds: 6 (0.15 s a day) and 7 (0.05 s). Weather tomorrow: starts the chosen event the next day, replacing any waiting or running one. Nothing in Gaea mode is saved, except the place: every switch is on again at the next start.",
        "F2"),
    e("settings", "Settings", Topic::Game, "Opens the settings: how much save history each game keeps.", "Settings apply to all games and are remembered next to Phloem.exe.", ""),
    e("history", "Save history", Topic::Game,
        "Besides its normal save, each game keeps earlier points you can go back to. In Load, Saves lists them; playing from one starts a separate copy.",
        "Choose how many in Settings. Seasons, then years (the default): one point per season for the latest year, then one per year, 10 at most. Months, then years: one per month for the latest year, then one per year, 16 at most. Every year: the 10 latest years. Every month, no limit: one per month, never deleted. Latest only: no earlier points. A choice that would delete points says how many first and waits for Apply. The original game and its history are never changed by playing from an earlier point. Save files are compressed.",
        ""),
    e("continue", "Continue", Topic::Game, "Opens the game you played last, paused, where you left it.", "", ""),
    e("load", "Load", Topic::Game,
        "Shows all your games. Click one to continue it.",
        "Each line shows the plant's name, its year and season, and when it was last played. A file that cannot be read is greyed out, with the reason in its tooltip; it is never changed.",
        ""),
    e("files", "Log file", Topic::Game,
        "Problems and crashes are written to phloem.log next to Phloem.exe, with your user and folder names removed.",
        "If the game ever closes unexpectedly, the next game says so in the event log.",
        ""),
    e("ground_life", "Life on the ground", Topic::World,
        "The world around you lives through the year: fallen leaves, moss, pollen, dew, rain and snow, mushrooms, butterflies and fireflies. All of it is only for looks.",
        "Fallen leaves pile up in autumn, mostly under trees, and rot away by summer. Moss grows in damp shade. Pollen drifts on spring and summer days, dew glints on damp mornings. Rain falls on wet days; below 1 C it falls as snow, which settles and melts on warm days. Wildflowers bloom in sunny patches from late spring through summer, each kind in its turn. In a dry spell the grass turns straw-coloured; after a freezing night the ground is white with frost; a storm bends the grass and sends leaves flying. In winter, trees that shed their leaves stand bare, only trunk and limbs. A dead tree stands as a grey snag for most of a year before it falls; in the rainforest, where wood rots fast, it stands pale and bleached for about two months. Puddles fill in low spots after heavy rain and dry up over a few days; fallen logs lie in the shade; mist hangs low on humid mornings; birds circle high by day. Mushrooms come up in damp shade in autumn; butterflies fly on warm, dry days; fireflies glow on summer nights. Grass, ferns and your plant's leaves sway in the breeze, a little more on cloudy days (your leaves rest when you zoom far out). In the rainforest the floor is dark green, mossy and wet, with puddles, mist and mushrooms; in the dry season it browns, dry leaves pile up, puddles, mushrooms and mist go, and trees that drop their leaves stand bare until the rains. All of this is only for looks: it does not change the game. It keeps moving while the game is paused.",
        ""),
    e("whats_new", "What's new", Topic::Game,
        "What changed in each version.",
        "0.0.16: rainforest trees are mostly dipterocarps (tall, buttressed, broad crowns), not palms; dead trees rot there within two months; storm-felled trees lie flat.\n0.0.15: the rainforest is a real place: choose Woodland or Rainforest under Place when you start. Warm all year, a wet season and a three-month dry season in which plants rest (aestivation); thin soil, mostly evergreen neighbours, late and early rains; the dry season browns the ground and bares some trees. A warning if your stores look thin for it.\n0.0.14: trees that shed their leaves stand truly bare in winter.\n0.0.13: the version shown in the title; neighbouring trees fork into real limbs (bare and branching in winter) with four crown styles per kind; aphids, growing and resting shoot tips, dry grass, frost, storms, thirsty and dead neighbours, real leaf litter and heat haze are now drawn; seed fluff when the neighbours seed in late summer; puddles, logs, mist and birds.\n0.0.12: the version you are playing is shown in the window title and on the seed screen.\n0.0.11: more art: wildflowers; conifers, low shrub mounds and leafy herb clumps; falling rain and snow that settles on cold days; autumn mushrooms, butterflies, fireflies; a Rainforest look switch in Gaea mode.\n0.0.10: manual saves (Save as, Ctrl+Shift+S) that are never deleted for you; deciduous plants really drop their leaves in winter so light reaches the ground; a better autopilot that wakes fewer side buds.\n0.0.9: your plant's leaves sway in the breeze.\n0.0.8: art pass: one soft colour palette, leaf shapes per species, bark that darkens with age, faceted rocks and tree crowns, fallen leaves, moss, swaying grass, pollen and dew.\n0.0.7: neighbours' roots in Below, other plants colour in autumn and stand bare in winter, no messages for your own bud and pruning clicks.\n0.0.6: Gaea mode for testing (switches, fills, faster speeds, weather on call, light grid), and Keep on seeds when rerolling.\n0.0.5: save history (earlier points per game, chosen in Settings) and smaller, compressed save files.\n0.0.4: new versions are picked up the next time you start the game, even if one arrived while you were playing.\n0.0.3: saving (autosave on close and each season, Save, Continue, Load) and this Guide.\n0.0.2: seed choice with previews, a paused start at the slowest speed, the plant marker, Home, Autopilot, the Below layer, new buttons and tooltips, no console window.\n0.0.1: the first playable plant.",
        ""),
];

pub fn entry(key: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.key == key)
}

/// The tooltip for a control: its name, its tip, and its key.
pub fn tip(key: &str) -> String {
    match entry(key) {
        Some(e) if e.keys.is_empty() => format!("{}\n{}", e.name, e.tip),
        Some(e) => format!("{}\n{}\nKey: {}", e.name, e.tip, e.keys),
        None => key.to_string(),
    }
}

//! Arabic text of the Cheats and Graphics pages: (English as in the code, Arabic).

pub const AR: &[(&str, &str)] = &[
    // Cheats: shared banner
    ("The server is running. Changes here apply after a restart.", "الخادم يعمل. تُطبَّق التغييرات هنا بعد إعادة التشغيل."),
    ("Restart server", "إعادة تشغيل الخادم"),
    // Cheats: mod menu
    ("In-game mod menu", "قائمة المود داخل اللعبة"),
    ("Mod menu", "قائمة المود"),
    ("Open it in the game: hold AIM and press MELEE.", "افتحها في اللعبة: اضغط مع الاستمرار على AIM ثم اضغط MELEE."),
    ("Only for", "فقط لـ"),
    ("everyone", "الجميع"),
    (
        "Player names separated by commas. Leave empty and every player on the server can open the menu.",
        "أسماء اللاعبين مفصولة بفواصل. اتركه فارغاً ليتمكن كل لاعب في الخادم من فتح القائمة.",
    ),
    (
        "FIRE = down     AIM = up     USE = select     MELEE = back     AIM + MELEE = close",
        "FIRE = لأسفل     AIM = لأعلى     USE = اختيار     MELEE = رجوع     AIM + MELEE = إغلاق",
    ),
    (
        "D-pad or keys 1 2 = up / down     4 = select     3 = back",
        "أزرار الاتجاه أو المفتاحان 1 2 = لأعلى / لأسفل     4 = اختيار     3 = رجوع",
    ),
    ("Copy arrow-key command", "نسخ أمر مفاتيح الأسهم"),
    (
        "To use the arrow keys: paste it once into the game console (~). Each player does this once.",
        "لاستخدام مفاتيح الأسهم: الصق الأمر مرة واحدة في وحدة تحكم اللعبة (~). يفعل كل لاعب ذلك مرة واحدة.",
    ),
    (
        "Player: god mode, infinite ammo, auto revive, invisible, run speed, fly, teleport, save and return to a position.\nWeapons: give any weapon of the map, Pack-a-Punch one or all, max ammo, no spread.\nZombies: kill all, insta-kill, freeze, speed, bring to crosshair, stop spawning.\nAlso: points, perks, power-ups, rounds, power and doors, low gravity, and actions on everyone or one player.",
        "اللاعب: وضع الإله، ذخيرة لا نهائية، إنعاش تلقائي، إخفاء، سرعة الجري، الطيران، الانتقال الفوري، حفظ موقع والعودة إليه.\nالأسلحة: إعطاء أي سلاح في الخريطة، Pack-a-Punch لسلاح واحد أو للجميع، أقصى ذخيرة، بدون انتشار.\nالزومبي: قتل الجميع، قتل فوري، تجميد، السرعة، جلبهم إلى مركز التصويب، إيقاف الظهور.\nأيضاً: النقاط، الامتيازات، الإمدادات، الجولات، الكهرباء والأبواب، الجاذبية المنخفضة، وإجراءات على الجميع أو على لاعب واحد.",
    ),
    (
        "Everything is off: the server runs a normal game and no extra script is placed in the server folder.",
        "كل شيء متوقف: يشغّل الخادم لعبة عادية ولا يُوضع أي سكربت إضافي في مجلد الخادم.",
    ),
    // Cheats: every player
    ("For every player, from the start", "لكل اللاعبين، منذ البداية"),
    ("These work without the menu.", "تعمل هذه الخيارات دون القائمة."),
    ("God mode", "وضع الإله"),
    ("Nobody takes damage.", "لا يتلقى أحد ضرراً."),
    ("Infinite ammo", "ذخيرة لا نهائية"),
    ("Weapons and grenades never run out.", "لا تنفد الأسلحة ولا القنابل."),
    ("All perks", "كل الامتيازات"),
    ("Everyone starts with every perk of the map.", "يبدأ الجميع بكل امتيازات الخريطة."),
    ("Insta-kill", "قتل فوري"),
    ("Zombies die in one hit, all game.", "يموت الزومبي بضربة واحدة طوال اللعبة."),
    ("Double points", "نقاط مضاعفة"),
    ("All game.", "طوال اللعبة."),
    ("Keep perks", "الاحتفاظ بالامتيازات"),
    ("Perks stay when a player goes down.", "تبقى الامتيازات عند سقوط اللاعب."),
    ("Starting points", "نقاط البداية"),
    ("Normal", "عادي"),
    // Graphics
    (
        "A server can only switch on what the game and the map already have. Nothing has to be installed by the players.",
        "يستطيع الخادم تفعيل ما تملكه اللعبة والخريطة فقط. لا يحتاج اللاعبون إلى تثبيت أي شيء.",
    ),
    ("Map look", "مظهر الخريطة"),
    ("Player display", "عرض اللاعب"),
    ("Not possible from a server", "غير ممكن من الخادم"),
    ("Fog off", "إيقاف الضباب"),
    ("Players see further: the map's fog is turned off in their game.", "يرى اللاعبون أبعد: يُطفأ ضباب الخريطة في لعبتهم."),
    ("No aiming blur", "بدون تمويه التصويب"),
    ("No blur around the edges when aiming down sights; a sharper view.", "بدون تمويه عند الأطراف أثناء التصويب؛ رؤية أوضح."),
    ("BOIII on the server: {}. Supported.", "BOIII على الخادم: {}. مدعوم."),
    (
        "BOIII on the server: {}. These need {} or newer, so they are left out for now. BOIII usually updates itself when the server starts; the version is checked again then.",
        "BOIII على الخادم: {}. تحتاج هذه الخيارات إلى الإصدار {} أو أحدث، لذا هي معطلة الآن. يحدّث BOIII نفسه عادةً عند تشغيل الخادم، ويُفحص الإصدار مرة أخرى حينها.",
    ),
    ("not found", "غير موجود"),
    (
        "Works for players whose BOIII is 3.1 or newer; older versions ignore it. Each player's own setting comes back when they leave.",
        "يعمل مع اللاعبين الذين يستخدمون BOIII 3.1 أو أحدث؛ تتجاهله الإصدارات الأقدم. تعود إعدادات كل لاعب الخاصة عند مغادرته.",
    ),
    (
        "Anti-aliasing, sharpening, brightness and ReShade-style filters are settings or programs on each player's own PC; a server cannot switch them, so they are not offered. Players set anti-aliasing and brightness in the game's own Options menu.",
        "تنعيم الحواف والحدّة والسطوع ومرشحات ReShade هي إعدادات أو برامج على جهاز كل لاعب؛ لا يستطيع الخادم تغييرها، لذلك لا تُعرض. يضبط اللاعبون تنعيم الحواف والسطوع من قائمة خيارات اللعبة نفسها.",
    ),
    ("A colour grade the map itself has, for every player. Only some maps have one.", "تدرّج لوني تملكه الخريطة نفسها، يراه كل اللاعبين. لا تملكه إلا بعض الخرائط."),
    ("The map looks as its makers meant it to.", "تظهر الخريطة كما قصد صانعوها."),
    ("Maps of the rotation:", "خرائط التناوب:"),
    ("This map:", "هذه الخريطة:"),
    ("Official maps with this look: {}.", "الخرائط الرسمية بهذا المظهر: {}."),
    // Graphics: looks (bsm-core)
    ("Black and white", "أبيض وأسود"),
    ("The map's own black-and-white film look.", "مظهر الفيلم الأبيض والأسود الخاص بالخريطة."),
    ("Negative", "سالب"),
    ("Inverted black and white, like a photo negative.", "أبيض وأسود معكوس، كنيجاتيف الصور."),
    ("Flare", "وهج"),
    ("Kino der Toten's bright, washed-out flash look.", "مظهر الوميض الساطع الباهت في Kino der Toten."),
    ("Turned", "Turned"),
    ("The red-tinted vision of the Turned game mode.", "الرؤية ذات الصبغة الحمراء في نمط اللعب Turned."),
    ("has this look", "فيها هذا المظهر"),
    ("does not have this look; stays as it is", "ليس فيها هذا المظهر؛ تبقى كما هي"),
    ("Workshop map: checked when it loads, skipped if it has none", "خريطة Workshop: تُفحص عند التحميل، وتُتجاوز إن لم يكن فيها"),
];

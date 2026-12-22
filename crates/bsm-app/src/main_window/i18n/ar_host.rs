//! Arabic text of the Host, Friends and Setup pages: (English as in the code, Arabic).

pub const AR: &[(&str, &str)] = &[
    // Host: map and mod
    ("Map", "الخريطة"),
    ("Server", "الخادم"),
    ("Map rotation", "تدوير الخرائط"),
    ("Saved games", "الألعاب المحفوظة"),
    ("Presets", "الإعدادات المسبقة"),
    ("Mod", "المود"),
    ("No mod", "بدون مود"),
    ("{} (not installed)", "{} (غير مثبتة)"),
    ("{}   (workshop)", "{}   (ورشة)"),
    (
        "A rotation is set below. The server starts on its first map.",
        "تم ضبط تدوير للخرائط أدناه. يبدأ الخادم بأول خريطة فيه.",
    ),
    (
        "No Zombies maps found. Is Black Ops III with Zombies installed?",
        "لم يتم العثور على خرائط Zombies. هل Black Ops III مع Zombies مثبتة؟",
    ),
    (
        "More maps and mods: subscribe in the Steam Workshop, let Steam finish, then \
    press \"Check again\" on the Setup page. Friends need the same map or mod; the game offers the \
    download when they join.",
        "للمزيد من الخرائط والمودات: اشترك في ورشة Steam، وانتظر حتى ينتهي Steam، ثم اضغط \
\"إعادة الفحص\" في صفحة الإعداد. يحتاج أصدقاؤك إلى الخريطة أو المود نفسه؛ وتعرض اللعبة \
التنزيل عند انضمامهم.",
    ),
    // Host: server details
    ("Name", "الاسم"),
    ("Password", "كلمة المرور"),
    ("none: anyone can join", "بدون: يستطيع أي شخص الانضمام"),
    ("Players", "اللاعبون"),
    ("UDP port", "منفذ UDP"),
    (
        "Change it only if 27017 is taken. The game on this PC uses the next free port.",
        "غيّره فقط إذا كان 27017 مستخدماً. تستخدم اللعبة على هذا الجهاز المنفذ الحر التالي.",
    ),
    // Host: rotation
    (
        "Play several maps one after another: when a game ends, the server loads \
    the next map, and starts again at the top after the last. Leave it empty to stay on one map.",
        "العب عدة خرائط تباعاً: عند انتهاء اللعبة يحمّل الخادم الخريطة التالية، \
ويبدأ من الأولى بعد الأخيرة. اتركها فارغة للبقاء على خريطة واحدة.",
    ),
    (
        "Several workshop maps: joining players are only offered the download \
    of the map being played. They need the others already.",
        "عدة خرائط من الورشة: يُعرض على اللاعبين المنضمين تنزيل الخريطة الجارية فقط. \
ويجب أن تكون الخرائط الأخرى لديهم مسبقاً.",
    ),
    (
        "This rotation has a workshop map, so this program changes the map: when \
    a game ends it restarts the server on the next one. Keep this window open. Players are dropped at \
    the change and rejoin with the same invite.",
        "يحتوي هذا التدوير على خريطة من الورشة، لذلك يتولى هذا البرنامج تغيير الخريطة: \
عند انتهاء اللعبة يعيد تشغيل الخادم على الخريطة التالية. أبقِ هذه النافذة مفتوحة. \
يُفصل اللاعبون عند التغيير ويعودون بالدعوة نفسها.",
    ),
    ("Up", "أعلى"),
    ("Down", "أسفل"),
    ("Remove", "إزالة"),
    ("Add to rotation", "إضافة إلى التدوير"),
    ("Clear", "مسح"),
    // Host: saved games
    (
        "Save from the mod menu in the game (Save / Load, slots 1-3), or let it save at \
    the start of every round. A save keeps the round, the power, and each player's points, weapons with \
    ammo, and perks. Doors, buildables and easter-egg progress are not saved.",
        "احفظ من قائمة المود داخل اللعبة (حفظ / تحميل، الخانات 1-3)، أو دعها تحفظ \
في بداية كل جولة. يحفظ الحفظ الجولة والكهرباء ونقاط كل لاعب وأسلحته مع الذخيرة \
والمزايا. لا تُحفظ الأبواب والمبنيات وتقدم البيضة الخفية.",
    ),
    ("Autosave every round", "حفظ تلقائي كل جولة"),
    ("Autosave every {} rounds", "حفظ تلقائي كل {} جولات"),
    (
        "Saves to the slot \"auto\". Applies at the next server start. More save options: In-game page.",
        "يُحفظ في الخانة \"auto\". يسري عند بدء الخادم التالي. خيارات حفظ أخرى في صفحة داخل اللعبة.",
    ),
    ("Next start continues from slot {}.", "سيستكمل البدء التالي من الخانة {}."),
    ("New game instead", "لعبة جديدة بدلاً من ذلك"),
    ("No saved games yet.", "لا توجد ألعاب محفوظة بعد."),
    ("Autosave", "حفظ تلقائي"),
    ("Slot {}", "الخانة {}"),
    ("Round {}", "الجولة {}"),
    ("power on", "الكهرباء تعمل"),
    ("Delete", "حذف"),
    ("Chosen", "مختار"),
    ("Continue", "استكمال"),
    ("{}   {} points   {} weapon(s)   {} perk(s)", "{}   {} نقطة   {} سلاح   {} ميزة"),
    // Host: presets
    (
        "A preset remembers the map, the mod and the cheat switches.",
        "يتذكر الإعداد المسبق الخريطة والمود ومفاتيح الغش.",
    ),
    ("Choose a preset", "اختر إعداداً مسبقاً"),
    ("Load", "تحميل"),
    ("Name for the current choices", "اسم للخيارات الحالية"),
    ("Save as preset", "حفظ كإعداد مسبق"),
    // Friends
    ("Invite", "الدعوة"),
    ("Tunnel address (Playit)", "عنوان النفق (Playit)"),
    ("Can friends reach me?", "هل يستطيع أصدقائي الوصول إلي؟"),
    (
        "Friends open the game console with the ~ key and paste this:",
        "يفتح أصدقاؤك وحدة تحكم اللعبة بمفتاح ~ ويلصقون هذا:",
    ),
    ("Copy", "نسخ"),
    ("Other addresses of this PC", "عناوين أخرى لهذا الجهاز"),
    ("same home network", "الشبكة المنزلية نفسها"),
    ("friends in your Radmin VPN network", "الأصدقاء في شبكة Radmin VPN الخاصة بك"),
    ("shared or VPN address", "عنوان مشترك أو VPN"),
    ("public address of this PC", "العنوان العام لهذا الجهاز"),
    (
        "For friends over the internet when your provider shares one public address \
    (4G/5G) and you do not use a VPN: a free UDP tunnel such as playit.gg, pointing to 127.0.0.1 and \
    your server port.",
        "للأصدقاء عبر الإنترنت عندما يشارك مزودك عنواناً عاماً واحداً (4G/5G) ولا تستخدم VPN: \
نفق UDP مجاني مثل playit.gg، يشير إلى 127.0.0.1 ومنفذ خادمك.",
    ),
    ("Needs the form host:port", "يجب أن يكون بالشكل host:port"),
    ("Use the tunnel address in invites", "استخدام عنوان النفق في الدعوات"),
    ("Keep the tunnel program running while you host.", "أبقِ برنامج النفق يعمل أثناء الاستضافة."),
    ("Check network", "فحص الشبكة"),
    ("This takes a few seconds.", "يستغرق هذا بضع ثوانٍ."),
    (
        "Looks at the firewall, your public address and the BOIII server list. Changes nothing.",
        "يفحص جدار الحماية وعنوانك العام وقائمة خوادم BOIII. لا يغيّر أي شيء.",
    ),
    // Setup
    ("Checklist", "قائمة التحقق"),
    ("Server files", "ملفات الخادم"),
    ("Folders", "المجلدات"),
    ("OK", "جاهز"),
    ("Setup does it", "يتولاه الإعداد"),
    ("Needs you", "يحتاج منك"),
    ("Info", "معلومة"),
    ("Checking this PC...", "جارٍ فحص هذا الجهاز..."),
    ("Run setup", "تشغيل الإعداد"),
    ("Check again", "إعادة الفحص"),
    ("Repair files", "إصلاح الملفات"),
    (
        "Compares every game file with its source and replaces damaged ones. \
    Use it if the server stays at \"loading the map\".",
        "يقارن كل ملف من اللعبة بمصدره ويستبدل التالف منها. \
استخدمه إذا بقي الخادم عند \"loading the map\".",
    ),
    (
        "The free Steam tool \"Call of Duty: Black Ops III - Unranked Dedicated Server\". Needed once.",
        "أداة Steam المجانية \"Call of Duty: Black Ops III - Unranked Dedicated Server\". مطلوبة مرة واحدة.",
    ),
    ("Install through Steam", "التثبيت عبر Steam"),
    ("Easiest. When Steam has finished, press Start server.", "الأسهل. عندما ينتهي Steam، اضغط تشغيل الخادم."),
    (
        "Without the Steam client: steamcmd. Only your login name goes here; \
    the password is typed in steamcmd's own window.",
        "بدون برنامج Steam: عبر steamcmd. يُكتب هنا اسم الدخول فقط؛ \
وتُكتب كلمة المرور في نافذة steamcmd نفسها.",
    ),
    ("Steam login name", "اسم دخول Steam"),
    ("Download with steamcmd", "التنزيل عبر steamcmd"),
    ("Change", "تغيير"),
    ("Open", "فتح"),
    ("not found", "غير موجود"),
    ("Automatic folders", "مجلدات تلقائية"),
];

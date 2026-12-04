import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/church_wording.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';

void main() {
  test('Eastern Catholic videos are of the Byzantine rite, others of the Latin', () {
    expect(ChurchWording.riteOf('Divine Liturgy | Ukrainian Greek Catholic Church'),
        ChurchRite.byzantine);
    expect(ChurchWording.riteOf('Byzantine Catholic Vespers'), ChurchRite.byzantine);
    expect(ChurchWording.riteOf('Santa Messa presieduta da Papa Leone XIV'), ChurchRite.latin);
    expect(ChurchWording.riteOf('Greek Orthodox Vespers'), isNull);
  });

  test('Catholic videos in any language are Catholic, Eastern Catholic ones too', () {
    for (final text in [
      'Santa Messa presieduta da Papa Leone XIV',
      'Catholic Answers: Why do Catholics pray the Rosary?',
      'Divine Liturgy | Ukrainian Greek Catholic Church',
      'Byzantine Catholic Vespers',
      '天主教主日弥撒',
      'Msza Święta na żywo z parafii katolickiej',
    ]) {
      expect(ChurchWording.isCatholicText(text), isTrue, reason: text);
    }
  });

  test('Orthodox, Protestant and other videos are not', () {
    for (final text in [
      'Divine Liturgy at the Russian Orthodox Cathedral',
      'Greek Orthodox Vespers',
      '东正教圣事',
      'Sunday sermon with Pastor John | Baptist church',
      '基督教主日崇拜',
      'How to cook pasta',
      '',
    ]) {
      expect(ChurchWording.isCatholicText(text), isFalse, reason: text);
    }
  });

  test('the Pope in any language is Catholic', () {
    for (final text in [
      'Le pape Léon XIV en Turquie',
      'Papież Leon XIV w Turcji',
      'O Papa Leão XIV na Turquia',
      'Il Papa in Turchia',
      'Leo XIV: first year',
      'La Santa Sede risponde'
    ]) {
      expect(ChurchWording.isCatholicText(text), isTrue, reason: text);
    }
    expect(ChurchWording.isCatholicText('La papa es una verdura'), isFalse);
  });

  test("a Catholic channel's videos are Catholic though their titles say nothing", () {
    VideoItem item(String id, String title, String channel) => VideoItem(
        id: id,
        title: title,
        channel: channel,
        channelId: channel,
        url: 'https://www.youtube.com/watch?v=$id');
    expect(ChurchWording.riteOfVideo(item('a', 'My morning routine', 'UCnoted')), isNull);
    ChurchWording.noteChannel('UCnoted', ChurchRite.latin);
    expect(ChurchWording.riteOfVideo(item('a', 'My morning routine', 'UCnoted')), ChurchRite.latin);
    // Three Catholic videos of eight seen make a channel Catholic.
    for (final (i, title) in [
      'Praying the rosary',
      'Why I go to Holy Mass',
      'Day 1',
      'Day 2',
      'Day 3',
      'Day 4',
      'Day 5',
      'Day 6'
    ].indexed) {
      ChurchWording.riteOfVideo(item('t$i', title, 'UCseen'));
    }
    expect(ChurchWording.riteOfChannel('UCseen'), isNull);
    ChurchWording.riteOfVideo(item('t8', 'Our Lady of Fatima', 'UCseen'));
    // Shown again, a video is not counted again.
    ChurchWording.riteOfVideo(item('t8', 'Our Lady of Fatima', 'UCseen'));
    expect(ChurchWording.riteOfChannel('UCseen'), ChurchRite.latin);
    expect(ChurchWording.riteOfVideo(item('t9', 'Day 7', 'UCseen')), ChurchRite.latin);
    expect(ChurchWording.riteOfChannel('UCother'), isNull);
  });

  test('a video counts its channel and description', () {
    VideoItem item(String channel) => VideoItem(
        id: 'x',
        title: 'Sunday reflection',
        channel: channel,
        url: 'https://www.youtube.com/watch?v=x');
    expect(ChurchWording.isCatholicVideo(item('Vatican News')), isTrue);
    expect(ChurchWording.isCatholicVideo(item('Daily Talks')), isFalse);
    expect(
        ChurchWording.isCatholicVideo(item('Daily Talks'),
            description: 'From the Archdiocese of Milan'),
        isTrue);
  });

  test('Catholic preachers in Italian and other languages are Catholic', () {
    for (final text in [
      'I Domenica di Avvento - omelia 2026',
      'Omelia della Festa di san Bartolomeo Apostolo - 2026',
      'Omelia  della Solennità di Maria Assunta in cielo - 2026',
      'Solennità di Cristo Re dell\'Universo',
      'Homilía del domingo',
      'Homilia do Padre Fábio',
      'Homélie du dimanche',
      'Homilia na uroczystość Wszystkich Świętych',
      'Hochfest der Gottesmutter',
      'Via Crucis al Colosseo',
      'Introduzione alla teologia morale',
    ]) {
      expect(ChurchWording.isCatholicText(text), isTrue, reason: text);
    }
    for (final text in [
      'Heilige Mis vanuit de parochie',
      'Mše svatá z katedrály',
      'Svätá omša - nedeľa',
      'Vasárnapi szentmise',
      'Krunica uživo',
      'Sekmadienio šv. Mišios',
      'Thánh lễ Chúa Nhật',
      'Santo Rosaryo ngayong gabi',
      'Misa dari Paroki Santo Yosef',
      'Воскресная месса',
      'Papa Leone XIV - Ватикан',
      'ロザリオの祈り',
      '주일 미사 강론',
      'Popiežius Leonas XIV',
    ]) {
      expect(ChurchWording.isCatholicText(text), isTrue, reason: text);
    }
    // Adventists are not Advent, and a Protestant sermon stays one.
    expect(ChurchWording.isCatholicText('Chiesa avventista: culto del sabato'), isFalse);
    expect(ChurchWording.isCatholicText('Predica evangelica della domenica'), isFalse);
  });

  test("a cleric's channel is Catholic though its titles say nothing", () {
    VideoItem item(String id, String title, String channel) => VideoItem(
        id: id,
        title: title,
        channel: channel,
        channelId: 'UC$channel',
        url: 'https://www.youtube.com/watch?v=$id');
    const serva = '"Ecco la serva del Signore: avvenga per me secondo la tua parola"';
    for (final channel in [
      'fra Alberto Grandi',
      'Frate Indovino',
      'Fray Nelson Medina',
      'Frei Gilson',
      'Padre Paulo Ricardo',
      'Pe. Fábio de Melo',
      'Fr. Mike Schmitz',
      'don Fabio Rosini',
      'suor Angela',
      'Ks. Jan Kowalski',
      'o. Adam Szustak',
      'Pater Anselm',
      'Père Pierre-Hervé Grosjean',
      'Abbé Pierre',
      'Otec Pavol',
      'Romo Agus',
      'Lm. Giuse Nguyễn',
      'Pál atya',
      '황창연 신부',
      'don Ivan Grubišić',
    ]) {
      expect(ChurchWording.riteOfVideo(item('c$channel', serva, channel)), ChurchRite.latin,
          reason: channel);
      expect(ChurchWording.riteOfName(channel), ChurchRite.latin, reason: channel);
    }
    for (final channel in [
      'Don Moen',
      'Frank Sinatra',
      'Francesco Rossi',
      'Padres e figli',
      'Pe.Ter Games',
      'Easy Italian',
      'Pastor John',
      'Otto Wolf',
      'Patermann',
      '',
    ]) {
      expect(ChurchWording.riteOfName(channel), isNull, reason: channel);
    }
    // "fra" inside a title is Italian for "between", not a friar.
    expect(ChurchWording.riteOfVideo(item('t', 'fra due giorni', 'Easy Italian')), isNull);
    // A title naming another church keeps a priest's title from counting.
    expect(ChurchWording.riteOfVideo(item('o', 'Orthodox Vespers', 'Fr. Seraphim')), isNull);
    // A playlist's owner counts too: TitleText passes the channel first.
    expect(ChurchWording.riteOfAbout(serva, channel: 'fra Alberto Grandi'), ChurchRite.latin);
  });

  test('only Chinese translations of Catholic text change', () {
    // Without lumtub_core nothing changes, and other targets never do.
    expect(ChurchWording.apply('God bless', 'en', rite: ChurchRite.latin), 'God bless');
    expect(ChurchWording.apply('上帝保佑', 'zh-CN', rite: null), '上帝保佑');
  });

  test('with lumtub_core, Catholic Chinese translations take the Church\'s words', () {
    if (NativeCore.instance == null) return markTestSkipped('needs lumtub_core');
    const latin = ChurchRite.latin;
    expect(ChurchWording.apply('西门彼得对约翰说：上帝的弥赛亚来了', 'zh-CN', rite: latin), '西满伯多禄对若望说：天主的默西亚来了');
    expect(ChurchWording.apply('他行了神迹，神父来了', 'zh-CN', rite: latin), '他行了神迹，神父来了');
    expect(ChurchWording.apply('上帝的弥赛亚', 'ja', rite: latin), '上帝的弥赛亚');
    expect(
        ChurchWording.apply('“看哪，耶和华的仆人，要照你的话来到我身上。”', 'zh-CN',
            rite: latin,
            original: '"Ecco la serva del Signore: avvenga per me secondo la tua parola"'),
        '“看哪，上主的婢女，要照你的话来到我身上。”');
    // 耶和华 for a plain "Lord" becomes 上主 whatever the original says.
    expect(ChurchWording.apply('耶和华啊，求你垂听', 'zh-CN', rite: latin), '上主啊，求你垂听');
    expect(
        ChurchWording.apply('圣父抵达罗马', 'zh-CN',
            rite: latin, original: 'Il Santo Padre arriva a Roma'),
        '教宗抵达罗马');
    expect(ChurchWording.apply('我们向圣父祈祷', 'zh-CN', rite: latin, original: 'Preghiamo il Padre'),
        '我们向圣父祈祷');
    expect(ChurchWording.apply('四旬期', 'zh-CN', rite: ChurchRite.byzantine, original: 'Great Lent'),
        '大斋期');
    ChurchWording.hongKong = () => false;
    expect(ChurchWording.apply('那位牧師在主持彌撒。阿門', 'zh-TW', rite: latin), '那位神父在主持彌撒。阿們');
    ChurchWording.hongKong = () => true;
    expect(ChurchWording.apply('那位牧師在主持彌撒。阿門', 'zh-TW', rite: latin), '那位神父在主持彌撒。亞孟');
    expect(ChurchWording.apply('和好聖事', 'zh-HK', rite: latin), '修和聖事');
  });
}

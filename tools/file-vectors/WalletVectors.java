// Makes the file test vectors in crates/wallet/tests/vectors/ with kotlinx.serialization 1.11.0 (the library
// Plenty Wallet 0.20.4 writes its files with), building each card exactly as 0.20.4's WalletItem.serverData() and
// toJson() do, and wallet.json as WalletBackup.write does. Run from the repo root:
//
//   C=~/.gradle/caches/modules-2/files-2.1
//   CP=$(ls $C/org.jetbrains.kotlinx/kotlinx-serialization-json-jvm/1.11.0/*/*.jar):$(ls $C/org.jetbrains.kotlinx/kotlinx-serialization-core-jvm/1.11.0/*/*-1.11.0.jar):$(ls $C/org.jetbrains.kotlin/kotlin-stdlib/2.2.10/*/kotlin-stdlib-2.2.10.jar)
//   javac -cp "$CP" -d /tmp/wv tools/file-vectors/WalletVectors.java && java -cp "$CP:/tmp/wv" WalletVectors crates/wallet/tests/vectors

import kotlinx.serialization.json.*;
import java.nio.file.*;
import java.util.*;

public class WalletVectors {
    static JsonElement s(String v) { return JsonElementKt.JsonPrimitive(v); }
    static JsonElement n(Long v) { return v == null ? JsonNull.INSTANCE : JsonElementKt.JsonPrimitive(v); }
    static JsonElement i(int v) { return JsonElementKt.JsonPrimitive(v); }
    static JsonElement b(boolean v) { return JsonElementKt.JsonPrimitive(v); }
    static String hex(int c) { return String.format("#%06X", c & 0xFFFFFF); }

    static class Card {
        String id, kind = "card", name, number = "", format = "NONE", shown = "", group = "", note = "", balance = "", unit = "";
        int colour = 0xFF5C3A21;
        Long from, expiry, whenAt;
        boolean starred, archived, local, dirty = true, deleted;
        String front = "", back = "", pass = "", frontHash = "", backHash = "", passHash = "", where = "", share = "private", owner = "";
        long made, used, rev;
        int uses;

        Map<String, JsonElement> serverData() {
            Map<String, JsonElement> m = new LinkedHashMap<>();
            m.put("kind", s(kind)); m.put("name", s(name)); m.put("number", s(number)); m.put("format", s(format));
            m.put("shown", s(shown)); m.put("colour", s(hex(colour))); m.put("group", s(group)); m.put("note", s(note));
            m.put("balance", s(balance)); m.put("unit", s(unit)); m.put("from", n(from)); m.put("expiry", n(expiry));
            m.put("starred", b(starred)); m.put("archived", b(archived)); m.put("front", s(frontHash)); m.put("back", s(backHash));
            m.put("pass", s(passHash)); m.put("when", n(whenAt)); m.put("where", s(where)); m.put("made", n(made));
            return m;
        }

        Map<String, JsonElement> toJson(boolean withSync) {
            Map<String, JsonElement> m = new LinkedHashMap<>();
            m.put("id", s(id));
            m.putAll(serverData());
            m.put("frontFile", s(front)); m.put("backFile", s(back)); m.put("passFile", s(pass));
            m.put("used", n(used)); m.put("uses", i(uses)); m.put("share", s(share)); m.put("local", b(local));
            if (withSync) { m.put("owner", s(owner)); m.put("rev", n(rev)); m.put("dirty", b(dirty)); m.put("deleted", b(deleted)); }
            return m;
        }
    }

    static List<Card> cards() {
        List<Card> out = new ArrayList<>();
        Card a = new Card();
        a.id = "6f1c2a9e-3b7d-4c55-9a10-2f4e8b6d1c01"; a.name = "FreshMart Rewards"; a.number = "9300601482214"; a.format = "EAN_13";
        a.colour = 0xFF2F7D4A; a.group = "Shopping"; a.balance = "1240"; a.unit = "points"; a.expiry = 1845986400000L; a.starred = true;
        a.front = "6f1c2a9e-3b7d-4c55-9a10-2f4e8b6d1c01-front-mj3x1k2"; a.back = "6f1c2a9e-3b7d-4c55-9a10-2f4e8b6d1c01-back-mj3x1k9";
        a.frontHash = "Qk9Ub1ZhbHVlLWZyb250LWhhc2gtZm9yLXRlc3Q"; a.made = 1765000000000L; a.used = 1797204000000L; a.uses = 42;
        a.share = "household"; a.rev = 7; a.dirty = false;
        out.add(a);
        Card f = new Card();
        f.id = "b2d4f6a8-1c3e-4a5b-8d7f-9e0a1b2c3d4e"; f.kind = "pass"; f.name = "PLENTY AIR BNE → MEL"; f.number = "M1SMITH/JOHN          EABC123 BNEMELQF 0612 339Y012A0042 100";
        f.format = "PDF_417"; f.shown = "Seat 12A"; f.colour = 0xFF16365C; f.group = "Tickets"; f.whenAt = 1797253080000L; f.where = "Gate 4";
        f.expiry = 1797336000000L; f.pass = "b2d4f6a8-1c3e-4a5b-8d7f-9e0a1b2c3d4e-pass-mj3y0a1"; f.made = 1797100000000L; f.uses = 3; f.used = 1797200000000L;
        out.add(f);
        Card g = new Card();
        g.id = "0a0b0c0d-0e0f-4a1b-9c2d-3e4f5a6b7c8d"; g.name = "Café ☕ Gift"; g.number = "6006491234567890"; g.format = "CODE_128";
        g.colour = 0x802F7D4A; g.balance = "27.50"; g.unit = "AUD"; g.note = "From Nan's \"birthday\" card\nKeep it\tsafe / \\ \u0001";
        g.from = 1764547200000L; g.expiry = 1798725600000L; g.archived = true; g.made = 1764547200001L;
        out.add(g);
        Card d = new Card();
        d.id = "11111111-2222-4333-8444-555555555555"; d.kind = "id"; d.name = "Driver licence"; d.number = "12345678";
        d.colour = 0xFF1E3A5F; d.group = "ID"; d.expiry = 1893420000000L; d.local = true; d.made = 1700000000000L;
        d.front = "11111111-2222-4333-8444-555555555555-front-l0abc12";
        out.add(d);
        return out;
    }

    public static void main(String[] args) throws Exception {
        Path dir = Paths.get(args[0]);
        Json pretty = JsonKt.Json(Json.Default, bld -> { bld.setIgnoreUnknownKeys(true); bld.setPrettyPrint(true); return kotlin.Unit.INSTANCE; });

        // the backup's wallet.json (WalletBackup.write): toJson(withSync = false) without the file and hash keys,
        // then the files that went in
        List<JsonElement> list = new ArrayList<>();
        for (Card c : cards()) {
            Map<String, JsonElement> m = new LinkedHashMap<>();
            for (Map.Entry<String, JsonElement> e : c.toJson(false).entrySet()) {
                if (!Arrays.asList("frontFile", "backFile", "passFile", "front", "back", "pass").contains(e.getKey())) m.put(e.getKey(), e.getValue());
            }
            if (!c.front.isEmpty()) m.put("frontFile", s("files/" + c.id + "-front"));
            if (!c.back.isEmpty()) m.put("backFile", s("files/" + c.id + "-back"));
            if (!c.pass.isEmpty()) m.put("passFile", s("files/" + c.id + ".pkpass"));
            list.add(new JsonObject(m));
        }
        Map<String, JsonElement> root = new LinkedHashMap<>();
        root.put("app", s("wallet")); root.put("version", i(1)); root.put("cards", new JsonArray(list));
        Files.write(dir.resolve("wallet-backup-0.20.4.json"), pretty.encodeToString(JsonObject.Companion.serializer(), new JsonObject(root)).getBytes("UTF-8"));

        Map<String, JsonElement> empty = new LinkedHashMap<>();
        empty.put("app", s("wallet")); empty.put("version", i(1)); empty.put("cards", new JsonArray(new ArrayList<>()));
        Files.write(dir.resolve("wallet-backup-empty-0.20.4.json"), pretty.encodeToString(JsonObject.Companion.serializer(), new JsonObject(empty)).getBytes("UTF-8"));

        // the phone's own list (WalletStore.save): every card's toJson(), as kotlinx's toString(), one with a
        // delete still to send and one someone shared
        List<Card> all = cards();
        Card gone = new Card();
        gone.id = "99999999-8888-4777-8666-555555555555"; gone.name = "Old gym"; gone.made = 1600000000000L; gone.rev = 3; gone.deleted = true;
        all.add(gone);
        Card theirs = new Card();
        theirs.id = "emily.c0ffee00-0000-4000-8000-000000000001"; theirs.name = "Emily's library card"; theirs.number = "LIB-0042"; theirs.format = "CODE_39";
        theirs.share = "people:me=view"; theirs.owner = "emily"; theirs.rev = 12; theirs.dirty = false; theirs.made = 1790000000000L;
        all.add(theirs);
        List<JsonElement> items = new ArrayList<>();
        for (Card c : all) items.add(new JsonObject(c.toJson(true)));
        Files.write(dir.resolve("wallet-list-0.20.4.json"), new JsonArray(items).toString().getBytes("UTF-8"));
    }
}

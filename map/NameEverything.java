// Names what is known in ka.exe 1.0.2, then writes a list of every named function.
// Script arguments: <commands.tsv> <known.tsv> <functions.tsv to write> <ranges.tsv to write>
//@category Klingon Academy
import ghidra.app.cmd.disassemble.DisassembleCommand;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.data.StringDataInstance;
import ghidra.program.model.listing.*;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.*;
import java.nio.file.*;
import java.util.*;
import java.util.regex.*;

public class NameEverything extends GhidraScript {
    private static final Pattern SOURCE = Pattern.compile("(?i)^c:\\\\ka\\\\game\\\\(.+\\.(?:c|cpp|h))$");
    private static final Pattern PREFIX = Pattern.compile("^(?!Usage|Config)([A-Za-z_][A-Za-z0-9_]{4,40}(?:::[A-Za-z0-9_]+)?)(?:\\(\\))?: +[^%\\s].*", Pattern.DOTALL);
    private final Map<Address, String> why = new HashMap<>();

    private Function functionAt(Address a) throws Exception {
        Function f = getFunctionAt(a);
        if (f != null) return f;
        if (getInstructionAt(a) == null) {
            Function inside = getFunctionContaining(a);
            if (inside == null) new DisassembleCommand(a, null, true).applyTo(currentProgram, monitor);
        }
        return createFunction(a, null);
    }

    private boolean name(Address a, String name, String note, String source) throws Exception {
        Function f = functionAt(a);
        if (f == null) return false;
        f.setName(name, SourceType.USER_DEFINED);
        if (!note.isEmpty()) f.setComment(note);
        why.put(a, source);
        return true;
    }

    private long word(long at) throws Exception {
        return getInt(toAddr(at)) & 0xffffffffL;
    }

    private boolean inside(long at) {
        return currentProgram.getMemory().contains(toAddr(at));
    }

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        // forget the guesses of an earlier run, so every run starts equal
        for (Function f : currentProgram.getFunctionManager().getFunctions(true))
            if (f.getName().startsWith("maybe_")) f.setName(null, SourceType.DEFAULT);
        int commands = 0, known = 0, missed = 0;
        Set<String> used = new HashSet<>();
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (line.startsWith("#") || line.isBlank()) continue;
            String[] c = line.split("\t", -1); // number, name, arguments, returns, address
            if (c.length < 5 || c[4].isEmpty()) continue;
            String shared = used.add(c[4]) ? "" : " (shared with another command)";
            if (!shared.isEmpty()) continue;
            String note = "Script command " + c[0] + ", " + c[2] + " argument(s), " + (c[3].equals("yes") ? "gives a value" : "gives nothing");
            if (name(toAddr(c[4]), "cmd_" + c[1], note, "script command")) commands++; else missed++;
        }
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (line.startsWith("#") || line.isBlank()) continue;
            String[] c = line.split("\t", -1);
            Address a = toAddr(c[0]);
            if (c[1].equals("function")) {
                if (name(a, c[2], c.length > 3 ? c[3] : "", "worked out by hand")) known++; else missed++;
            } else {
                createLabel(a, c[2], true, SourceType.USER_DEFINED);
                if (c.length > 3) setPlateComment(a, c[3]);
                known++;
            }
        }

        // Text the function uses can give away its source file, and sometimes its own name.
        Map<Address, String> files = new HashMap<>();
        Map<Address, Set<String>> guesses = new HashMap<>();
        DataIterator all = currentProgram.getListing().getDefinedData(true);
        while (all.hasNext() && !monitor.isCancelled()) {
            Data d = all.next();
            if (!d.hasStringValue()) continue;
            String text = StringDataInstance.getStringDataInstance(d).getStringValue();
            if (text == null) continue;
            Matcher source = SOURCE.matcher(text), prefix = PREFIX.matcher(text);
            boolean isSource = source.matches(), isPrefix = prefix.matches();
            if (!isSource && !isPrefix) continue;
            for (Reference r : getReferencesTo(d.getAddress())) {
                Function f = getFunctionContaining(r.getFromAddress());
                if (f == null) continue;
                if (isSource) files.put(f.getEntryPoint(), source.group(1).replace('\\', '/'));
                else guesses.computeIfAbsent(f.getEntryPoint(), k -> new TreeSet<>()).add(prefix.group(1));
            }
        }
        // Only trust a guess when the function names itself once, and no other function claims it.
        Map<String, Integer> claims = new HashMap<>();
        for (Set<String> g : guesses.values()) for (String s : g) claims.merge(s, 1, Integer::sum);
        int fromText = 0;
        for (Map.Entry<Address, Set<String>> e : guesses.entrySet()) {
            Function f = getFunctionAt(e.getKey());
            if (e.getValue().size() != 1 || f.getSymbol().getSource() != SourceType.DEFAULT) continue;
            String guess = e.getValue().iterator().next();
            if (claims.get(guess) != 1) continue;
            f.setName("maybe_" + guess.replace("::", "_"), SourceType.ANALYSIS);
            why.put(e.getKey(), "its own log message (a guess)");
            fromText++;
        }

        // The game kept its class names. Follow them: name record <- class record <- table of functions.
        // Ghidra's own search for these finds only one class in this program.
        Map<Address, String> owners = new HashMap<>();
        Map<Address, Integer> depth = new HashMap<>();
        Set<String> classes = new TreeSet<>();
        Map<Long, List<Long>> pointers = new HashMap<>(); // value -> where it is stored
        for (MemoryBlock block : getMemoryBlocks()) {
            if (block.isExecute() || !block.isInitialized() || block.getName().startsWith(".rsrc")) continue;
            long start = block.getStart().getOffset(), end = block.getEnd().getOffset();
            for (long at = start; at + 3 <= end; at += 4) {
                long value = word(at);
                if (inside(value)) pointers.computeIfAbsent(value, k -> new ArrayList<>()).add(at);
            }
        }
        for (Address found : findBytes(currentProgram.getMinAddress(), "\\.\\?A[VU][A-Za-z_]", 5000)) {
            StringBuilder raw = new StringBuilder();
            for (Address p = found.add(4); getByte(p) != 0 && raw.length() < 200; p = p.add(1)) raw.append((char) getByte(p));
            String[] parts = raw.toString().replaceAll("@@$", "").split("@"); // inner class first
            Collections.reverse(Arrays.asList(parts));
            String owner = String.join("::", parts);
            for (long type : pointers.getOrDefault(found.getOffset() - 8, List.of())) {
                long record = type - 12;
                if (!inside(record) || word(record) != 0 || !inside(word(record + 16))) continue;
                long bases = word(word(record + 16) + 8);
                if (bases < 1 || bases > 100) continue;
                for (long pointer : pointers.getOrDefault(record, List.of())) {
                    int i = 0;
                    for (long slot = pointer + 4; ; slot += 4, i++) {
                        Address target = toAddr(word(slot));
                        MemoryBlock block = currentProgram.getMemory().getBlock(target);
                        if (block == null || !block.isExecute()) break;
                        Function f = functionAt(target);
                        if (f == null) break;
                        // a function shared by several classes belongs to the one with the fewest ancestors
                        if (bases < depth.getOrDefault(f.getEntryPoint(), Integer.MAX_VALUE)) {
                            depth.put(f.getEntryPoint(), (int) bases);
                            owners.put(f.getEntryPoint(), owner + "\t" + i);
                        }
                    }
                    if (i > 0) {
                        classes.add(owner);
                        createLabel(toAddr(pointer + 4), "table_" + owner.replaceAll("[^A-Za-z0-9_]", "_"), true, SourceType.USER_DEFINED);
                    }
                }
            }
        }
        for (Map.Entry<Address, String> e : owners.entrySet()) {
            Function f = getFunctionAt(e.getKey());
            if (f.getSymbol().getSource() == SourceType.DEFAULT)
                f.setName(e.getValue().replaceAll("[^A-Za-z0-9_]+", "_"), SourceType.ANALYSIS);
        }

        int total = 0, library = 0, inClass = 0;
        List<String> out = new ArrayList<>();
        out.add("# Every function in ka.exe 1.0.2 that has a name or a known class or source file. Made by NameEverything.java.");
        out.add("# address\tname\tclass\tplace in the class's table\tsource file\thow it is known");
        List<String> ranges = new ArrayList<>();
        ranges.add("# Where every function in ka.exe 1.0.2 starts, and its last byte. Made by NameEverything.java.");
        for (Function f : currentProgram.getFunctionManager().getFunctions(true)) {
            if (!f.isExternal()) ranges.add(f.getEntryPoint() + "\t" + f.getBody().getRangeContaining(f.getEntryPoint()).getMaxAddress());
            // the compiler's clean-up code for errors is not a function of its own
            if (f.getName().startsWith("Unwind@") || f.getName().startsWith("Catch@") || f.isExternal()) continue;
            total++;
            Address a = f.getEntryPoint();
            String owner = owners.getOrDefault(a, "\t");
            String how = why.getOrDefault(a, "");
            boolean named = f.getSymbol().getSource() != SourceType.DEFAULT;
            if (owners.containsKey(a)) inClass++;
            if (how.isEmpty() && owners.containsKey(a)) { how = "in the class's table"; }
            if (how.isEmpty() && named && f.getSymbol().getSource() != SourceType.USER_DEFINED) { library++; how = "recognised library code"; }
            String file = files.getOrDefault(a, "");
            if (how.isEmpty() && !file.isEmpty()) how = "names its source file";
            if (!how.isEmpty()) out.add(a + "\t" + (named ? f.getName() : "") + "\t" + owner + "\t" + file + "\t" + how);
        }
        Files.write(Path.of(args[2]), out);
        Files.write(Path.of(args[3]), ranges);
        printf("MAP functions=%d commands=%d known=%d fromText=%d library=%d inClass=%d classes=%d sourceFiles=%d missed=%d%n",
            total, commands, known, fromText, library, inClass, classes.size(), new HashSet<>(files.values()).size(), missed);
    }
}

// Fcitx 5 module that renames the input method of Burmify versions before
// 0.2.0 ("burmese-phonetic") to "burmify" in the user's input method list
// (~/.config/fcitx5/profile). The package removes the old input method, so
// without this the user's list would silently lose it.
//
// It is loaded when Fcitx 5 starts (OnDemand=False), before Fcitx reads the
// profile, and only rewrites the file when it names the old input method.
// It doesn't link the engine, so it costs nothing when there is nothing to do.

#include <fcitx-utils/standardpath.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>

#include <cstdio>
#include <fstream>
#include <map>
#include <sstream>
#include <string>
#include <vector>

namespace {

const std::string OldName = "burmese-phonetic";
const std::string NewName = "burmify";

/// The profile with every `Name=` / `DefaultIM=` naming the old input method
/// renamed. Items in a group that already lists the new one are dropped.
/// Returns false if nothing changed.
bool migrateProfile(const std::string &text, std::string &out) {
    std::vector<std::string> lines;
    std::istringstream in(text);
    for (std::string line; std::getline(in, line);) {
        lines.push_back(line);
    }
    // Section of each line, and which groups already list the new name.
    std::vector<std::string> sectionOf(lines.size());
    std::vector<std::string> groupsWithNew;
    std::string section;
    auto groupOf = [](const std::string &s) {
        // "Groups/0/Items/1" -> "Groups/0"
        auto items = s.find("/Items/");
        return items == std::string::npos ? s : s.substr(0, items);
    };
    for (size_t i = 0; i < lines.size(); i++) {
        if (!lines[i].empty() && lines[i].front() == '[' && lines[i].back() == ']') {
            section = lines[i].substr(1, lines[i].size() - 2);
        }
        sectionOf[i] = section;
        if (lines[i] == "Name=" + NewName && section.find("/Items/") != std::string::npos) {
            groupsWithNew.push_back(groupOf(section));
        }
    }
    // Items naming the old input method in a group that already lists the
    // new one are removed whole (header included).
    std::vector<std::string> dropped;
    for (size_t i = 0; i < lines.size(); i++) {
        const std::string &sec = sectionOf[i];
        if (lines[i] == "Name=" + OldName && sec.find("/Items/") != std::string::npos) {
            for (const auto &g : groupsWithNew) {
                if (g == groupOf(sec)) {
                    dropped.push_back(sec);
                }
            }
        }
    }
    bool changed = !dropped.empty();
    std::map<std::string, int> nextItem;
    std::ostringstream result;
    for (size_t i = 0; i < lines.size(); i++) {
        std::string line = lines[i];
        const std::string &sec = sectionOf[i];
        bool drop = false;
        for (const auto &d : dropped) {
            drop = drop || d == sec;
        }
        if (drop) {
            continue;
        }
        // Renumber the items that are left: Fcitx reads Items/0, Items/1, …
        // and stops at the first gap.
        if (!dropped.empty() && line == "[" + sec + "]" && sec.find("/Items/") != std::string::npos) {
            line = "[" + groupOf(sec) + "/Items/" + std::to_string(nextItem[groupOf(sec)]++) + "]";
        }
        if (line == "Name=" + OldName && sec.find("/Items/") != std::string::npos) {
            line = "Name=" + NewName;
            changed = true;
        } else if (line == "DefaultIM=" + OldName) {
            line = "DefaultIM=" + NewName;
            changed = true;
        }
        result << line << '\n';
    }
    out = result.str();
    return changed;
}

class BurmifyMigrate : public fcitx::AddonInstance {
public:
    BurmifyMigrate() {
        const auto &paths = fcitx::StandardPath::global();
        const std::string path = paths.userDirectory(fcitx::StandardPath::Type::PkgConfig) + "/profile";
        std::ifstream file(path);
        if (!file) {
            return;
        }
        std::stringstream text;
        text << file.rdbuf();
        std::string updated;
        if (!migrateProfile(text.str(), updated)) {
            return;
        }
        const std::string tmp = path + ".burmify-tmp";
        {
            std::ofstream outFile(tmp, std::ios::trunc);
            outFile << updated;
            if (!outFile) {
                std::remove(tmp.c_str());
                return;
            }
        }
        std::rename(tmp.c_str(), path.c_str());
    }
};

class BurmifyMigrateFactory : public fcitx::AddonFactory {
    fcitx::AddonInstance *create(fcitx::AddonManager *) override { return new BurmifyMigrate; }
};

} // namespace

FCITX_ADDON_FACTORY(BurmifyMigrateFactory);

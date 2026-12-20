package it.lucamaiolini.aicharaplay.companion.updater

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class GitHubUpdatePolicyTest {

    @Test
    fun allowlistAcceptsOnlyOfficialGitHubHttpsOrigins() {
        assertTrue(GitHubUpdatePolicy.isAllowedApiUrl("https://api.github.com/repos/Blackstar90210/AI-Chara-Play/releases"))
        assertFalse(GitHubUpdatePolicy.isAllowedApiUrl("http://api.github.com/repos/Blackstar90210/AI-Chara-Play/releases"))
        assertFalse(GitHubUpdatePolicy.isAllowedApiUrl("https://github.com/repos/Blackstar90210/AI-Chara-Play/releases"))
        assertFalse(GitHubUpdatePolicy.isAllowedApiUrl("https://api.github.com:8443/repos/a/b"))
        assertFalse(GitHubUpdatePolicy.isAllowedApiUrl("https://user:pass@api.github.com/repos/a/b"))

        assertTrue(GitHubUpdatePolicy.isAllowedDownloadUrl("https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.3.0/app.apk"))
        assertTrue(GitHubUpdatePolicy.isAllowedDownloadUrl("https://objects.githubusercontent.com/github-production-release-asset/123"))
        assertTrue(GitHubUpdatePolicy.isAllowedDownloadUrl("https://release-assets.githubusercontent.com/asset/123"))
        assertTrue(GitHubUpdatePolicy.isAllowedDownloadUrl("https://github-releases.githubusercontent.com/asset/123"))

        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("http://github.com/Blackstar90210/AI-Chara-Play/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://github.com.evil.example/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://evil.example/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://192.168.1.10/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://github.com:9443/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://token@github.com/app.apk"))
        assertFalse(GitHubUpdatePolicy.isAllowedDownloadUrl("https://github.com/altro-utente/altro-repo/releases/download/v1/app.apk"))
    }

    @Test
    fun safeApkFilenameRejectsTraversalAndWrongExtension() {
        assertTrue(GitHubUpdatePolicy.isSafeApkFilename("AI-Chara-Play-Companion-v2.3.0-alpha.2.apk"))
        assertFalse(GitHubUpdatePolicy.isSafeApkFilename("../evil.apk"))
        assertFalse(GitHubUpdatePolicy.isSafeApkFilename("sub/dir.apk"))
        assertFalse(GitHubUpdatePolicy.isSafeApkFilename("sub\\dir.apk"))
        assertFalse(GitHubUpdatePolicy.isSafeApkFilename("app.zip"))
        assertFalse(GitHubUpdatePolicy.isSafeApkFilename(""))
    }

    @Test
    fun semVerOrdersPrereleasesAndStableCorrectly() {
        assertTrue(GitHubUpdatePolicy.compareSemVer("2.3.0-alpha.2", "2.3.0-alpha.1") > 0)
        assertTrue(GitHubUpdatePolicy.compareSemVer("2.3.0-rc.1", "2.3.0-alpha.9") > 0)
        assertTrue(GitHubUpdatePolicy.compareSemVer("2.3.0", "2.3.0-rc.1") > 0)
        assertTrue(GitHubUpdatePolicy.compareSemVer("v2.3.0", "2.2.0") > 0)
        assertEquals(0, GitHubUpdatePolicy.compareSemVer("v2.3.0-alpha.2", "2.3.0-alpha.2"))
        assertTrue(GitHubUpdatePolicy.compareSemVer("2.2.0", "2.3.0-alpha.1") < 0)
        assertEquals(0, GitHubUpdatePolicy.compareSemVer("2.foo.1", "2.0.0"))
        assertNull(GitHubUpdatePolicy.computeEtaSeconds(1000L, 0.0))
        assertNull(GitHubUpdatePolicy.computeEtaSeconds(1000L, Double.NaN))
        assertEquals("calcolo…", GitHubUpdatePolicy.formatEta(null))
        assertEquals("45s", GitHubUpdatePolicy.formatEta(45L))
        assertEquals("2 min 5s", GitHubUpdatePolicy.formatEta(125L))
        assertEquals("1 h 10 min", GitHubUpdatePolicy.formatEta(4200L))
    }

    @Test
    fun selectBestReleaseHandlesPrereleaseFilterAndPairsSha256Asset() {
        val sampleDigest = "41dd03e34fa591a79fa797663e67d27a204befaff36367f957c343d458e93be1"
        val releases = listOf(
            GitHubReleaseDto(
                tagName = "v2.3.0-alpha.3",
                name = "v2.3.0-alpha.3",
                prerelease = true,
                draft = false,
                body = "- Prima novità\n- Seconda novità",
                assets = listOf(
                    GitHubAssetDto(
                        name = "AI-Chara-Play-Companion-v2.3.0-alpha.3.apk",
                        size = 49_000_000L,
                        browserDownloadUrl = "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.3.0-alpha.3/AI-Chara-Play-Companion-v2.3.0-alpha.3.apk",
                        digest = "sha256:$sampleDigest"
                    ),
                    GitHubAssetDto(
                        name = "AI-Chara-Play-Companion-v2.3.0-alpha.3.apk.sha256",
                        size = 110L,
                        browserDownloadUrl = "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.3.0-alpha.3/AI-Chara-Play-Companion-v2.3.0-alpha.3.apk.sha256"
                    )
                )
            ),
            GitHubReleaseDto(
                tagName = "v2.2.0",
                name = "v2.2.0",
                prerelease = false,
                draft = false,
                assets = listOf(
                    GitHubAssetDto(
                        name = "AI-Chara-Play-Companion-v2.2.0.apk",
                        size = 49_000_000L,
                        browserDownloadUrl = "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.2.0/AI-Chara-Play-Companion-v2.2.0.apk"
                    )
                )
            ),
            GitHubReleaseDto(
                tagName = "v2.4.0",
                name = "Draft",
                prerelease = false,
                draft = true,
                assets = listOf(
                    GitHubAssetDto(
                        name = "AI-Chara-Play-Companion-v2.4.0.apk",
                        size = 49_000_000L,
                        browserDownloadUrl = "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.4.0/AI-Chara-Play-Companion-v2.4.0.apk"
                    )
                )
            )
        )

        val (bestPre, isNewerPre) = GitHubUpdatePolicy.selectBestRelease(
            releases = releases,
            currentVersion = "2.3.0-alpha.2",
            includePrereleases = true
        )
        assertTrue(isNewerPre)
        assertNotNull(bestPre)
        assertEquals("2.3.0-alpha.3", bestPre!!.version)
        assertEquals(sampleDigest, bestPre.expectedSha256)
        assertNotNull(bestPre.sha256DownloadUrl)
        assertEquals(2, bestPre.notesPreview.size)

        val (bestStable, isNewerStable) = GitHubUpdatePolicy.selectBestRelease(
            releases = releases,
            currentVersion = "2.2.0",
            includePrereleases = false
        )
        assertFalse(isNewerStable)
        assertEquals("2.2.0", bestStable?.version)
    }

    @Test
    fun parseAndComputeSha256WorkCorrectly() {
        val hex = "72c92a37ae8c305934ec5e99408361d7b0c2807ef4266d1f85eca84f594c6cef"
        assertEquals(hex, GitHubUpdatePolicy.parseSha256Hex("$hex  AI-Chara-Play.apk\n"))
        assertEquals(hex, GitHubUpdatePolicy.parseSha256Hex("sha256:${hex.uppercase()}"))
        assertNull(GitHubUpdatePolicy.parseSha256Hex("hash-non-valido"))

        val tmp = File.createTempFile("aicp_sha_test", ".bin")
        try {
            tmp.writeText("abc", Charsets.UTF_8)
            assertEquals(
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                GitHubUpdatePolicy.computeFileSha256(tmp)
            )
        } finally {
            tmp.delete()
        }
    }
}

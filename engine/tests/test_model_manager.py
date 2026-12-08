"""Test sul Gestore Modelli GGUF (validazione header, importazione, catalogo)."""

from pathlib import Path
import pytest

from engine.database import Database
from engine.model_manager import GGUF_MAGIC, RECOMMENDED_CATALOG, ModelManager, is_valid_gguf_file


def test_recommended_catalog_is_uncensored_and_fits_hardware() -> None:
    assert len(RECOMMENDED_CATALOG) >= 5
    actors = [m for m in RECOMMENDED_CATALOG if m["role"] == "actor"]
    directors = [m for m in RECOMMENDED_CATALOG if m["role"] == "director"]
    assert len(actors) >= 3
    assert len(directors) >= 2

    for entry in RECOMMENDED_CATALOG:
        assert entry["download_url"].startswith("https://huggingface.co/")
        assert entry["download_url"].endswith(".gguf")
        assert entry["filename"].endswith(".gguf")
        assert entry["size_gb"] > 0
        # Tutti i modelli consigliati devono essere varianti uncensored/abliterated/RP
        label = (entry["name"] + " " + entry["description"]).lower()
        assert "uncensored" in label or "abliterated" in label
        if entry["role"] == "actor":
            assert entry["mem_estimated_mb"] <= 15500
        else:
            assert entry["mem_estimated_mb"] <= 3500


def test_gguf_validation_and_import(tmp_path: Path) -> None:
    db = Database(tmp_path / "models.db", seed_demo=False)
    models_dir = tmp_path / "models"
    mgr = ModelManager(models_dir, db)

    # File non valido (senza magic bytes GGUF)
    bad_file = tmp_path / "finto.gguf"
    bad_file.write_bytes(b"NOT_A_GGUF_FILE")
    assert is_valid_gguf_file(bad_file) is False
    with pytest.raises(ValueError):
        mgr.import_local_model(str(bad_file), "actor")

    # File .gguf valido (con magic bytes GGUF)
    good_file = tmp_path / "italiano-test.gguf"
    good_file.write_bytes(GGUF_MAGIC + b"\x03\x00\x00\x00" + b"\x00" * 4096)
    assert is_valid_gguf_file(good_file) is True

    imported = mgr.import_local_model(str(good_file), "actor", "Modello Test Italiano")
    assert imported["role"] == "actor"
    assert imported["name"] == "Modello Test Italiano"

    catalog = mgr.get_catalog_view()
    assert any(m["id"] == imported["id"] and m["status"] == "installed" for m in catalog)
    assert any(m["role"] == "actor" for m in catalog)
    assert any(m["role"] == "director" for m in catalog)

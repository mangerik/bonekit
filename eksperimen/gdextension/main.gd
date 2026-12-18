extends Label
## Calls the one Rust function and shows and prints the answer. The class is looked up by name, so a build without
## the library still starts and says so. With `-- --quit` it ends right after that.


func _ready() -> void:
	var answer := "FAILED: the class RustProof is not there"
	if ClassDB.class_exists("RustProof"):
		answer = "PROOF: 19 + 23 = %s" % ClassDB.class_call_static("RustProof", "add", 19, 23)
	text = answer
	print(answer)
	if "--quit" in OS.get_cmdline_user_args():
		get_tree().quit()

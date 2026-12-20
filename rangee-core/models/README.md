# Face models

`face_detector.tflite` and `face_landmarks_detector.tflite` are the face
detector (BlazeFace, short range) and the face landmark model (FaceMesh V2,
478 points) of Google's MediaPipe Face Landmarker. They were taken, unchanged,
out of `face_landmarker.task` (float16) as published at
<https://huggingface.co/litert-community/MediaPipe-FaceLandmarker>, which the
MediaPipe documentation links to
(<https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker>).

`face_recognition_sface_2021dec.onnx` is the face recognition model SFace of
the OpenCV Zoo: shown a face, it gives 128 numbers that are close for two
pictures of the same person. It was taken, unchanged, from
<https://huggingface.co/opencv/face_recognition_sface>, the copy OpenCV
publishes of
<https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface>,
whose README says: "All files in this directory are licensed under Apache 2.0
License". OpenCV does not say which photos it was trained on.

All three are licensed under the Apache License, Version 2.0: see `LICENSE`
in this folder. Rangée compiles them into its program and runs them on this
computer only.
